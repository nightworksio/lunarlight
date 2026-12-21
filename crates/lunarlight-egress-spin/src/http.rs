//! Requests sent through the host's `wasi:http`.

use std::fmt;
use std::future::{Future, poll_fn};
use std::task::Poll;
use std::time::Duration;

use lunarlight_egress::{Egress, NoResolver, Policy, Timeout, Unkept};
use lunarlight_http::{
    Capped, Headers, Http, HttpError, Method, Request, Response, UnansweredKind,
};
use wasip2::clocks::monotonic_clock::subscribe_duration;
use wasip2::http::outgoing_handler::handle;
use wasip2::http::types::{
    self, ErrorCode, Fields, IncomingResponse, OutgoingBody, OutgoingRequest, RequestOptions,
    Scheme, http_error_code,
};
use wasip2::io::poll::{Pollable, poll};
use wasip2::io::streams::StreamError;

use crate::asked::{Asked, nanoseconds};
use crate::error::unanswered;

/// The most of a body that is asked of the host at once: 64 KiB.
const PART: u64 = 65_536;

/// [`Http`] over the `wasi:http` of the host this runs on.
///
/// It is made by [`client`] alone, behind the policy: the host connects
/// wherever a URL leads, and there is nothing on a request it could be held to.
#[derive(Debug, Clone)]
pub struct SpinHttp {
    connect: Duration,
    idle: Duration,
    total: Option<Duration>,
}

/// A client that sends what `policy` allows, as far as the host can keep it.
///
/// `Policy::STANDARD.outward(Outward::NamesUnchecked)` is the one for URLs
/// that anybody else may choose. A name that leads inward is not caught under it.
///
/// # Errors
///
/// When the policy asks what the host cannot keep, as [`Unkept`] says. The
/// standard policy does, because it has names checked.
pub fn client(policy: Policy) -> Result<Egress<SpinHttp, NoResolver>, Unkept> {
    let http = SpinHttp {
        connect: policy.connect.get(),
        idle: policy.idle.get(),
        total: policy.total.map(Timeout::get),
    };
    Egress::hosted(http, policy)
}

impl Http for SpinHttp {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        poll_fn(move |_| {
            Poll::Ready(Asked::of(&request).and_then(|asked| {
                self.exchange(&request, &asked)
                    .map_err(|Failed(unanswered, why)| {
                        HttpError::new(unanswered, &request.url, why)
                    })
            }))
        })
    }
}

/// How far a request got, and why no further.
struct Failed(UnansweredKind, String);

impl Failed {
    fn refused(why: impl fmt::Display) -> Self {
        Self(UnansweredKind::Refused, why.to_string())
    }

    /// Timed out, for the reason the policy gives.
    fn timed_out(why: &str) -> Self {
        Self(UnansweredKind::TimedOut, why.to_owned())
    }
}

impl From<ErrorCode> for Failed {
    fn from(error: ErrorCode) -> Self {
        Self(unanswered(&error), error.to_string())
    }
}

/// The moment by which a request must have been answered to its end,
/// where it has one, and how long it may wait for any one thing on the way.
struct Deadline {
    total: Option<Pollable>,
    idle: Duration,
}

impl Deadline {
    /// The idle, from now: what a wait goes no longer than with nothing
    /// coming or going.
    fn quiet(&self) -> Pollable {
        subscribe_duration(nanoseconds(self.idle))
    }

    /// Waits for `awaited`, and no longer than the idle or than the moment
    /// allows.
    fn wait(&self, awaited: &Pollable) -> Result<(), Failed> {
        self.wait_within(awaited, &self.quiet())
    }

    /// Waits for `awaited`, and no longer than `quiet` or than the moment
    /// allows. Whether either has passed is asked even where `awaited` is
    /// ready, or an answer that is sent a little at a time would never
    /// end, nor would a stream that says it is ready and moves nothing.
    fn wait_within(&self, awaited: &Pollable, quiet: &Pollable) -> Result<(), Failed> {
        let mut waited = vec![awaited, quiet];
        waited.extend(&self.total);
        let ready = poll(&waited);
        if ready.contains(&2) {
            return Err(Failed::timed_out(Policy::TOTAL_PASSED));
        }
        // A poll ends once one of them is ready, so where neither the moment
        // nor the idle has passed, it is `awaited` that is.
        if ready.contains(&1) {
            return Err(Failed::timed_out(Policy::IDLE_PASSED));
        }
        Ok(())
    }
}

impl SpinHttp {
    /// What the host answers `request`, which is `asked`, with.
    fn exchange(&self, request: &Request, asked: &Asked) -> Result<Response, Failed> {
        let outgoing = outgoing(request.method, asked)?;
        let unsent = |()| Failed::refused("the host gave it no body");
        let body = outgoing.body().map_err(unsent)?;
        let options = RequestOptions::new();
        // A host may have no such limits. The deadline holds either way.
        let _ = options.set_connect_timeout(Some(nanoseconds(self.connect)));
        let _ = options.set_first_byte_timeout(Some(nanoseconds(self.idle)));
        let _ = options.set_between_bytes_timeout(Some(nanoseconds(self.idle)));
        let deadline = Deadline {
            total: self
                .total
                .map(|total| subscribe_duration(nanoseconds(total))),
            idle: self.idle,
        };
        let coming = handle(outgoing, Some(options))?;
        write(body, &request.body, &deadline)?;
        deadline.wait(&coming.subscribe())?;
        match coming.get() {
            Some(Ok(response)) => read(&response?, request, &deadline),
            _ => Err(ErrorCode::HttpResponseIncomplete.into()),
        }
    }
}

/// `asked` as the host takes one.
fn outgoing(method: Method, asked: &Asked) -> Result<OutgoingRequest, Failed> {
    let outgoing =
        OutgoingRequest::new(Fields::from_list(&asked.headers).map_err(|error| {
            Failed::refused(format!("one of its headers cannot be sent: {error}"))
        })?);
    let method = match method {
        Method::Get => types::Method::Get,
        Method::Head => types::Method::Head,
        Method::Post => types::Method::Post,
        Method::Put => types::Method::Put,
        Method::Patch => types::Method::Patch,
        Method::Delete => types::Method::Delete,
    };
    let scheme = if asked.secure {
        Scheme::Https
    } else {
        Scheme::Http
    };
    outgoing
        .set_method(&method)
        .and_then(|()| outgoing.set_scheme(Some(&scheme)))
        .and_then(|()| outgoing.set_authority(Some(&asked.authority)))
        .and_then(|()| outgoing.set_path_with_query(Some(&asked.path)))
        .map_err(|()| Failed::refused("the host does not take its URL"))?;
    Ok(outgoing)
}

/// Writes `bytes` as `body`, or as much of them as the host takes. It takes no
/// more once the connection failed or the service answered without reading to
/// the end, and which of the two it was is said by the answer.
fn write(body: OutgoingBody, mut bytes: &[u8], deadline: &Deadline) -> Result<(), Failed> {
    let Ok(stream) = body.write() else {
        return Ok(());
    };
    let ready = stream.subscribe();
    // The idle runs from the last byte the host took, so a stream that
    // says it is ready and has no room is waited on no longer than that.
    let mut quiet = deadline.quiet();
    while !bytes.is_empty() {
        // The moment and the idle end the loop by themselves too, so that
        // it goes on past neither where a wait comes back before its time.
        if deadline.total.as_ref().is_some_and(Pollable::ready) {
            return Err(Failed::timed_out(Policy::TOTAL_PASSED));
        }
        if quiet.ready() {
            return Err(Failed::timed_out(Policy::IDLE_PASSED));
        }
        deadline.wait_within(&ready, &quiet)?;
        let Ok(room) = stream.check_write() else {
            return Ok(());
        };
        let room = usize::try_from(room).unwrap_or(usize::MAX);
        let (part, rest) = bytes.split_at(room.min(bytes.len()));
        if stream.write(part).is_err() {
            return Ok(());
        }
        if !part.is_empty() {
            quiet = deadline.quiet();
        }
        bytes = rest;
    }
    drop(ready);
    drop(stream);
    // A failure to finish is the connection's, and the answer says it.
    let _ = OutgoingBody::finish(body, None);
    Ok(())
}

/// `response` with its body, which is absent where it is longer than the
/// request reads, and read no further than that. The answer to a `HEAD` has
/// none to read, whatever length it names.
fn read(
    response: &IncomingResponse,
    request: &Request,
    deadline: &Deadline,
) -> Result<Response, Failed> {
    // A value's bytes are read a character for each, as Fetch reads them,
    // so a byte past ASCII is read as every client reads it.
    let headers = Headers::received_bytes(response.headers().entries());
    let mut answer = Response::new(response.status(), headers, Vec::new()).within(request.reads());
    if request.method.answered_with_body() {
        let announced = answer.announced_length();
        answer.body = body(response, request.reads(), announced, deadline)?;
    }
    Ok(answer)
}

/// The body of `response`, or nothing where it is longer than `most`: not
/// read at all where `announced` says so, so that a body that then breaks
/// off or stalls is still too long rather than a failure.
fn body(
    response: &IncomingResponse,
    most: usize,
    announced: Option<u64>,
    deadline: &Deadline,
) -> Result<Option<Vec<u8>>, Failed> {
    let mut body = Capped::new(most);
    if body.announced(announced).is_err() {
        return Ok(None);
    }
    let unread = |()| ErrorCode::HttpResponseIncomplete;
    let incoming = response.consume().map_err(unread)?;
    let stream = incoming.stream().map_err(unread)?;
    let ready = stream.subscribe();
    // The idle runs from the last byte that came, so a stream that says it
    // is ready and hands over nothing is waited on no longer than that.
    let mut quiet = deadline.quiet();
    loop {
        // The moment and the idle end the loop by themselves too, as they
        // end the one that writes.
        if deadline.total.as_ref().is_some_and(Pollable::ready) {
            return Err(Failed::timed_out(Policy::TOTAL_PASSED));
        }
        if quiet.ready() {
            return Err(Failed::timed_out(Policy::IDLE_PASSED));
        }
        deadline.wait_within(&ready, &quiet)?;
        match stream.read(PART) {
            Ok(part) => {
                if !part.is_empty() {
                    quiet = deadline.quiet();
                }
                if body.push(&part).is_err() {
                    break;
                }
            }
            Err(StreamError::Closed) => break,
            Err(StreamError::LastOperationFailed(error)) => {
                let error = http_error_code(&error);
                return Err(error.unwrap_or(ErrorCode::HttpResponseIncomplete).into());
            }
        }
    }
    Ok(body.finish())
}
