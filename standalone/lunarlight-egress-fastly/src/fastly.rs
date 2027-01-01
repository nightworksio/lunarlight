//! Requests sent through dynamic backends. This file compiles only for a
//! Compute service, and is proved by the suite its example runs in Viceroy.

use std::future::ready;
use std::io::Read;
use std::time::{Duration, Instant};

use fastly::backend::BackendCreationError;
use fastly::http::request::SendErrorCause;
use fastly::http::{HeaderName, HeaderValue};
use fastly::{Backend, Body};
use lunarlight_egress::{Egress, NoResolver, Policy, Timeout, Unkept};
use lunarlight_http::{
    BodyPieces, Headers, Http, HttpError, Method, Request, Response, Streamed, StreamedHttp,
    UnansweredKind, UnconnectedKind,
};
use lunarlight_secret::SecretText;

use crate::asked::{Asked, Limits, Reach, unusable};
use crate::error::{unanswered, unconnected, unmade};

/// The most of a body that is read at once.
const PART: usize = 1 << 16;

/// [`Http`] and [`StreamedHttp`] over the dynamic backends of the Compute
/// service this runs in.
///
/// It is made by [`client`] alone, behind the policy: Fastly connects
/// wherever a URL leads, and there is nothing on a request it could be held
/// to.
#[derive(Debug, Clone)]
pub struct FastlyHttp {
    limits: Limits,
    total: Option<Duration>,
}

/// A client that sends what `policy` allows, as far as Fastly can keep it.
///
/// `Policy::STANDARD.outward(Outward::NamesUnchecked)` is the one for URLs
/// that anybody else may choose. A name that leads inward is not caught under it.
///
/// # Errors
///
/// When the policy asks what Fastly cannot keep, as [`Unkept`] says. The
/// standard policy does, because it has names checked.
pub fn client(policy: Policy) -> Result<Egress<FastlyHttp, NoResolver>, Unkept> {
    let http = FastlyHttp {
        limits: Limits::of(&policy),
        total: policy.total.map(Timeout::get),
    };
    Egress::hosted(http, policy)
}

/// The whole of what is streamed, so that one path sends both.
impl Http for FastlyHttp {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.stream(request).await?.whole().await
    }
}

impl StreamedHttp for FastlyHttp {
    fn stream(&self, request: Request) -> impl Future<Output = Result<Streamed, HttpError>> + Send {
        ready(Asked::of(&request).and_then(|asked| {
            self.exchange(&request, asked)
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
    /// The error of the request to `url` that failed so.
    fn of(self, url: &SecretText) -> HttpError {
        match self {
            Self::Unconnected(why, reason) => HttpError::unconnecting(url, why, reason),
            Self::Ended(unanswered, reason) => HttpError::new(unanswered, url, reason),
        }
    }

    fn refused(why: impl Into<String>) -> Self {
        Self::Ended(UnansweredKind::Refused, why.into())
    }

    /// A request that took longer than the policy's total.
    fn timed_out() -> Self {
        Self::Ended(UnansweredKind::TimedOut, Policy::TOTAL_PASSED.to_owned())
    }

    /// A request whose service sent nothing back for longer than the
    /// policy's idle.
    fn quiet() -> Self {
        Self::Ended(UnansweredKind::TimedOut, Policy::IDLE_PASSED.to_owned())
    }
}

/// The moment by which a request must have been answered to its end, and
/// the longest Fastly waits for any one part of the answer.
struct Deadline {
    end: Option<Instant>,
    wait: Duration,
}

impl Deadline {
    /// Fails where the moment has passed. It is asked after each part of an
    /// answer, so one that is sent a little at a time still ends.
    fn kept(&self) -> Result<(), Failed> {
        match self.end {
            Some(end) if Instant::now() > end => Err(Failed::timed_out()),
            _ => Ok(()),
        }
    }

    /// Why Fastly may have stopped waiting for what was awaited for
    /// `waited`: the moment has passed, or the wait for one part has, or
    /// nothing where neither has. That tells an answer that broke off
    /// because Fastly stopped waiting from one that broke off by itself.
    fn ran_out(&self, waited: Duration) -> Option<Failed> {
        match self.kept() {
            Err(failed) => Some(failed),
            Ok(()) => (waited >= self.wait).then(Failed::quiet),
        }
    }

    /// Why a request whose sending failed with `cause` after `waited` got no
    /// answer.
    ///
    /// Fastly stops waiting for the head of the answer once its wait for one
    /// part has gone, and a host may name that a failure of its own (Viceroy
    /// calls it an internal error), so a request that failed after that took
    /// too long. A cause that says nothing left is believed over the time,
    /// though: a backend that never accepts fails once the connect timeout is
    /// up, which can be after the wait for one part or the whole moment, and
    /// that request was still never sent, so it is safe to send again.
    fn unsent(&self, cause: &SendErrorCause, waited: Duration) -> Failed {
        let kind = unanswered(cause);
        if kind == UnansweredKind::Unconnected {
            return Failed::Unconnected(unconnected(cause), cause.to_string());
        }
        self.ran_out(waited)
            .unwrap_or_else(|| Failed::Ended(kind, cause.to_string()))
    }
}

impl FastlyHttp {
    /// What the service answers `request`, which is `asked`, with, its body
    /// still to be read.
    fn exchange(&self, request: &Request, asked: Asked) -> Result<Streamed, Failed> {
        let backend = self.backend(&asked)?;
        let mut sent = fastly::Request::new(method(request.method), asked.url);
        for (name, value) in &asked.headers {
            let name = HeaderName::from_bytes(name.as_bytes());
            let value = HeaderValue::from_bytes(value);
            let (Ok(name), Ok(value)) = (name, value) else {
                return Err(Failed::refused("one of its headers cannot be sent"));
            };
            sent.append_header(name, value);
        }
        // Each request goes to the service and its answer is no one else's:
        // without this Fastly answers from its cache where it can.
        sent.set_pass(true);
        sent.set_body(request.body.clone());
        let now = Instant::now();
        let deadline = Deadline {
            end: self.total.and_then(|total| now.checked_add(total)),
            wait: self.limits.wait(),
        };
        let mut answer = sent
            .send(backend)
            .map_err(|error| deadline.unsent(error.root_cause(), now.elapsed()))?;
        deadline.kept()?;
        let headers = Headers::received_bytes(
            answer
                .get_headers()
                .map(|(name, value)| (name.as_str().to_owned(), value.as_bytes())),
        );
        let status = answer.get_status().as_u16();
        let head = Response::new(status, headers, Vec::new()).within(request.reads());
        if !request.method.answered_with_body() {
            return Ok(Streamed::bare(head));
        }
        Ok(Streamed::new(
            head,
            Arriving {
                body: answer.take_body(),
                deadline,
                url: request.url.clone(),
            },
        ))
    }

    /// The backend `asked` goes through: the one made for its origin and
    /// these limits earlier in the service's run, or one made now.
    ///
    /// A backend found by its name is asked where it leads and what it
    /// sends as `Host`, whether the name was cut or not, and one that is
    /// not the one this client would have made is not used: the service's
    /// settings or another part of it may have made one under the name. One of the service's settings is never used, as Fastly
    /// does not tell how it checks a certificate.
    fn backend(&self, asked: &Asked) -> Result<Backend, Failed> {
        let name = asked.backend(self.limits);
        if let Ok(found) = Backend::from_name(&name)
            && found.exists()
        {
            let leads = Reach {
                dynamic: found.is_dynamic(),
                host: found.get_host(),
                port: found.get_port(),
                secure: found.is_ssl(),
                host_override: found
                    .get_host_override()
                    .map(|header| header.as_bytes().to_vec()),
            };
            if let Some(why) = unusable(asked, &leads) {
                return Err(Failed::refused(why));
            }
            return Ok(found);
        }
        let mut made = Backend::builder(&name, asked.target())
            .override_host(&asked.authority)
            .connect_timeout(self.limits.connect())
            .first_byte_timeout(self.limits.wait())
            .between_bytes_timeout(self.limits.wait());
        if asked.secure {
            made = made.enable_ssl().check_certificate(&asked.host);
            // A name is told to the service in the handshake; an address
            // is not, as TLS has no place for one there.
            if asked.domain {
                made = made.sni_hostname(&asked.host);
            }
        }
        made.finish().map_err(|error: BackendCreationError| {
            let (unanswered, why) = unmade(&error);
            Failed::Ended(unanswered, why)
        })
    }
}

/// `method` as Fastly names it.
fn method(method: Method) -> fastly::http::Method {
    match method {
        Method::Get => fastly::http::Method::GET,
        Method::Head => fastly::http::Method::HEAD,
        Method::Post => fastly::http::Method::POST,
        Method::Put => fastly::http::Method::PUT,
        Method::Patch => fastly::http::Method::PATCH,
        Method::Delete => fastly::http::Method::DELETE,
    }
}

/// The body of an answer as Fastly hands it over. Whether the time is up is
/// asked after each part, and a body that breaks off once it is, or once the
/// wait for one part has gone, is one that took too long, as Fastly stops
/// waiting between two parts then.
struct Arriving {
    body: Body,
    deadline: Deadline,
    url: SecretText,
}

impl Arriving {
    /// The next part of the body.
    fn part(&mut self) -> Result<Option<Vec<u8>>, Failed> {
        let mut part = vec![0; PART];
        let since = Instant::now();
        match self.body.read(&mut part) {
            Ok(0) => Ok(None),
            Ok(length) => {
                self.deadline.kept()?;
                part.truncate(length);
                Ok(Some(part))
            }
            Err(error) => {
                let broken = || Failed::Ended(UnansweredKind::Broken, error.to_string());
                Err(self
                    .deadline
                    .ran_out(since.elapsed())
                    .unwrap_or_else(broken))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A policy whose wait for one part is shorter than its wait to connect.
    fn quick_to_answer() -> (Deadline, Limits) {
        let policy = Policy::STANDARD.idle(Timeout::seconds::<5>());
        let limits = Limits::of(&policy);
        let deadline = Deadline {
            end: None,
            wait: limits.wait(),
        };
        (deadline, limits)
    }

    /// The error of a request whose sending failed with `cause` after
    /// `waited`.
    fn failed(deadline: &Deadline, cause: &SendErrorCause, waited: Duration) -> HttpError {
        let url = SecretText::plain("https://api.example/");
        deadline.unsent(cause, waited).of(&url)
    }

    #[test]
    fn a_backend_that_never_accepts_is_unconnected_past_the_wait() {
        let (deadline, limits) = quick_to_answer();
        assert!(limits.wait() < limits.connect());
        let unsent = failed(
            &deadline,
            &SendErrorCause::ConnectionTimeout,
            limits.connect(),
        );
        assert_eq!(unsent.unconnected(), Some(UnconnectedKind::TimedOut));
        assert_eq!(
            unsent.reason(),
            SendErrorCause::ConnectionTimeout.to_string()
        );
        let refused = failed(
            &deadline,
            &SendErrorCause::TlsCertificateError,
            limits.wait(),
        );
        assert_eq!(refused.unconnected(), Some(UnconnectedKind::Untrusted));
    }

    #[test]
    fn a_failure_past_the_wait_that_names_no_connection_took_too_long() {
        let (deadline, limits) = quick_to_answer();
        let late = failed(
            &deadline,
            &SendErrorCause::InternalError(None),
            limits.wait(),
        );
        assert_eq!(late.unanswered(), UnansweredKind::TimedOut);
        assert_eq!(late.reason(), Policy::IDLE_PASSED);
        let broken = failed(
            &deadline,
            &SendErrorCause::InternalError(None),
            Duration::ZERO,
        );
        assert_eq!(broken.unanswered(), UnansweredKind::Broken);
    }
}
