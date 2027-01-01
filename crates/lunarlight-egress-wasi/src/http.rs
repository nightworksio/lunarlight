//! Requests sent through the host's `wasi:http`.

use std::fmt;
use std::future::ready;
use std::time::Duration;

use lunarlight_egress::{Egress, NoResolver, Policy, Timeout, Unkept};
use lunarlight_http::{
    BodyPieces, Headers, Http, HttpError, Method, Request, Response, Streamed, StreamedHttp,
    UnansweredKind, UnconnectedKind,
};
use lunarlight_secret::SecretText;
use wasip2::clocks::monotonic_clock::subscribe_duration;
use wasip2::http::outgoing_handler::handle;
use wasip2::http::types::{
    self, ErrorCode, Fields, IncomingBody, IncomingResponse, OutgoingBody, OutgoingRequest,
    RequestOptions, Scheme, http_error_code,
};
use wasip2::io::poll::{Pollable, poll};
use wasip2::io::streams::{InputStream, StreamError};

use crate::asked::{Asked, nanoseconds};
use crate::error::{unanswered, unconnected};

/// The most of a body that is asked of the host at once: 64 KiB.
const PART: u64 = 65_536;

/// [`Http`] and [`StreamedHttp`] over the `wasi:http` of the host this runs on.
///
/// It is made by [`client`] alone, behind the policy: the host connects
/// wherever a URL leads, and there is nothing on a request it could be held to.
#[derive(Debug, Clone)]
pub struct WasiHttp {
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
pub fn client(policy: Policy) -> Result<Egress<WasiHttp, NoResolver>, Unkept> {
    let http = WasiHttp {
        connect: policy.connect.get(),
        idle: policy.idle.get(),
        total: policy.total.map(Timeout::get),
    };
    Egress::hosted(http, policy)
}

/// The whole of what is streamed, so that one path sends both.
impl Http for WasiHttp {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.stream(request).await?.whole().await
    }
}

impl StreamedHttp for WasiHttp {
    fn stream(&self, request: Request) -> impl Future<Output = Result<Streamed, HttpError>> + Send {
        ready(Asked::of(&request).and_then(|asked| {
            self.exchange(&request, &asked)
                .map_err(|failed| failed.of(&request.url))
        }))
    }
}

/// How far a request got, and why no further.
enum Failed {
    /// No connection was made, for why.
    Unconnected(UnconnectedKind, String),
    /// It ended otherwise.
    Ended(UnansweredKind, String),
}

impl Failed {
    fn refused(why: impl fmt::Display) -> Self {
        Self::Ended(UnansweredKind::Refused, why.to_string())
    }

    /// Timed out, for the reason the policy gives.
    fn timed_out(why: &str) -> Self {
        Self::Ended(UnansweredKind::TimedOut, why.to_owned())
    }

    /// The error of the request to `url` that failed so.
    fn of(self, url: &SecretText) -> HttpError {
        match self {
            Self::Unconnected(why, reason) => HttpError::unconnecting(url, why, reason),
            Self::Ended(unanswered, reason) => HttpError::new(unanswered, url, reason),
        }
    }
}

impl From<ErrorCode> for Failed {
    fn from(error: ErrorCode) -> Self {
        match unanswered(&error) {
            UnansweredKind::Unconnected => {
                Self::Unconnected(unconnected(&error), error.to_string())
            }
            ended => Self::Ended(ended, error.to_string()),
        }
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

impl WasiHttp {
    /// What the host answers `request`, which is `asked`, with, its body still
    /// to be read.
    fn exchange(&self, request: &Request, asked: &Asked) -> Result<Streamed, Failed> {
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
            Some(Ok(response)) => read(response?, request, deadline),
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

/// `response` with its body still to be read, by `deadline`. The answer to a
/// `HEAD` has none to read, whatever length it names.
fn read(
    response: IncomingResponse,
    request: &Request,
    deadline: Deadline,
) -> Result<Streamed, Failed> {
    // A value's bytes are read a character for each, as Fetch reads them,
    // so a byte past ASCII is read as every client reads it.
    let headers = Headers::received_bytes(response.headers().entries());
    let head = Response::new(response.status(), headers, Vec::new()).within(request.reads());
    if !request.method.answered_with_body() {
        return Ok(Streamed::bare(head));
    }
    let unread = |()| ErrorCode::HttpResponseIncomplete;
    let body = response.consume().map_err(unread)?;
    let stream = body.stream().map_err(unread)?;
    Ok(Streamed::new(
        head,
        Arriving {
            ready: stream.subscribe(),
            stream,
            _body: body,
            _response: response,
            deadline,
            url: request.url.clone(),
        },
    ))
}

/// A body as the host hands it over. What the host made of what is dropped
/// before it, so the fields are in that order: a stream's pollable, the
/// stream, the body and the response.
struct Arriving {
    ready: Pollable,
    stream: InputStream,
    _body: IncomingBody,
    _response: IncomingResponse,
    deadline: Deadline,
    url: SecretText,
}

impl Arriving {
    /// The next part of the body. The idle runs from when it is asked for, so
    /// a stream that says it is ready and hands over nothing is waited on no
    /// longer than that.
    fn part(&self) -> Result<Option<Vec<u8>>, Failed> {
        let quiet = self.deadline.quiet();
        loop {
            // The moment and the idle end the loop by themselves too, as they
            // end the one that writes.
            if self.deadline.total.as_ref().is_some_and(Pollable::ready) {
                return Err(Failed::timed_out(Policy::TOTAL_PASSED));
            }
            if quiet.ready() {
                return Err(Failed::timed_out(Policy::IDLE_PASSED));
            }
            self.deadline.wait_within(&self.ready, &quiet)?;
            match self.stream.read(PART) {
                Ok(part) if part.is_empty() => {}
                Ok(part) => return Ok(Some(part)),
                Err(StreamError::Closed) => return Ok(None),
                Err(StreamError::LastOperationFailed(error)) => {
                    let error = http_error_code(&error);
                    return Err(error.unwrap_or(ErrorCode::HttpResponseIncomplete).into());
                }
            }
        }
    }
}

impl BodyPieces for Arriving {
    fn piece(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, HttpError>> + Send {
        let part = self.part();
        ready(part.map_err(|failed| failed.of(&self.url)))
    }
}
