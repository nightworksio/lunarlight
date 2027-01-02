//! The runtime API: where it is, what is asked of it, and how each answer
//! is read.
//!
//! Every path and header here is as Lambda's documentation of the API
//! names it: <https://docs.aws.amazon.com/lambda/latest/dg/runtimes-api.html>.

use jiff::Timestamp;
use lunarlight_http::{Headers, HttpError, Method, Request, Response, TooLong, UnansweredKind};
use lunarlight_secret::SecretText;

use crate::error::{RunError, RuntimeError};
use crate::failure::Failure;
use crate::invocation::{Context, Invocation, RequestId};

/// The variable Lambda sets to where its runtime API is: a host and a port,
/// such as `127.0.0.1:9001`.
pub const RUNTIME_API: &str = "AWS_LAMBDA_RUNTIME_API";

/// The version of the runtime API, which every path names first.
pub const VERSION: &str = "2018-06-01";

/// The most of an event that is read by default: 6 MiB, the most Lambda
/// hands a function it invokes and waits for, and more than one it invokes
/// and does not wait for.
pub const MOST_EVENT_BYTES: usize = 6 * 1024 * 1024;

/// The header that names the invocation.
const ID: &str = "Lambda-Runtime-Aws-Request-Id";
/// The header of the moment the function is stopped, in milliseconds since
/// the epoch.
const DEADLINE: &str = "Lambda-Runtime-Deadline-Ms";
/// The header of the ARN the function was invoked by.
const FUNCTION_ARN: &str = "Lambda-Runtime-Invoked-Function-Arn";
/// The header of the X-Ray trace.
const TRACE_ID: &str = "Lambda-Runtime-Trace-Id";
/// The header a failure's kind is sent in beside its body.
const ERROR_TYPE: &str = "Lambda-Runtime-Function-Error-Type";

/// Where the runtime API is, and how much of an event is read from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Runtime {
    /// `http://<host:port>/2018-06-01/runtime`, which every path follows.
    base: String,
    most: usize,
}

impl Runtime {
    /// The runtime API at `address`, a host and a port as Lambda sets them
    /// in [`RUNTIME_API`], reading events of up to [`MOST_EVENT_BYTES`].
    ///
    /// # Errors
    ///
    /// [`RuntimeError::NotAnAddress`] where `address` is empty or holds
    /// anything but ASCII letters, digits and `.`, `-`, `_`, `:`, `[` and
    /// `]`: a host and a port, an IPv6 one in brackets, and nothing that
    /// would lead the requests' paths elsewhere.
    pub fn new(address: &str) -> Result<Self, RuntimeError> {
        let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b".-_:[]".contains(&byte);
        if address.is_empty() || !address.bytes().all(allowed) {
            return Err(RuntimeError::NotAnAddress);
        }
        Ok(Self {
            base: format!("http://{address}/{VERSION}/runtime"),
            most: MOST_EVENT_BYTES,
        })
    }

    /// The runtime API where `vars`, the process's environment, says it is.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Unset`] where [`RUNTIME_API`] is not set or is
    /// empty, and as [`new`](Self::new) says where it is set.
    pub fn from_vars(vars: impl Fn(&str) -> Option<String>) -> Result<Self, RuntimeError> {
        let address = vars(RUNTIME_API).filter(|address| !address.is_empty());
        Self::new(&address.ok_or(RuntimeError::Unset)?)
    }

    /// The runtime, reading events of up to `most` bytes: an invocation
    /// with a longer one fails as [`RuntimeError::TooLarge`], which names
    /// the limit that held.
    #[must_use]
    pub const fn reading(mut self, most: usize) -> Self {
        self.most = most;
        self
    }

    /// The request for the next invocation, which the runtime API answers
    /// once there is one.
    #[must_use]
    pub fn next(&self) -> Request {
        let url = format!("{}/invocation/next", self.base);
        Request::new(Method::Get, SecretText::plain(url)).at_most(self.most)
    }

    /// What comes of `answered`, the answer to [`next`](Self::next).
    ///
    /// A request that timed out is asked [`Again`](Next::Again): the wait
    /// for an invocation has no end, and a client's timer counts on while
    /// Lambda holds the function frozen. Any other failure to reach the
    /// runtime API, and an answer that is not a success, stop the runtime.
    /// A success is read as Lambda writes one: the invocation's id from
    /// `Lambda-Runtime-Aws-Request-Id`, which it cannot be answered
    /// without, its deadline from `Lambda-Runtime-Deadline-Ms`, its
    /// function's ARN and its trace from the headers that name them, each
    /// where there is one, and the event from the body. An invocation with
    /// an id that cannot be read further is answered with the failure that
    /// says why.
    #[must_use]
    pub fn invoked(&self, answered: Result<Response, HttpError>) -> Next {
        let response = match answered {
            Ok(response) => response,
            Err(error) if error.unanswered() == UnansweredKind::TimedOut => return Next::Again,
            Err(error) => return Next::Stop(RunError::Unreachable(error)),
        };
        if !response.succeeded() {
            return Next::Stop(RunError::Refused(response.status));
        }
        let Some(id) = header(&response.headers, ID).and_then(|id| RequestId::new(&id)) else {
            return Next::Stop(RunError::Unidentified);
        };
        let deadline = match header(&response.headers, DEADLINE).map(|text| moment(&text)) {
            None => None,
            Some(Some(deadline)) => Some(deadline),
            Some(None) => {
                return Next::Unanswerable(id, Failure::unreadable(RuntimeError::Deadline));
            }
        };
        let context = Context {
            deadline,
            function_arn: header(&response.headers, FUNCTION_ARN),
            trace_id: header(&response.headers, TRACE_ID),
            id,
        };
        let Some(event) = response.body else {
            let too_large = TooLong::new(response.most).into();
            return Next::Unanswerable(context.id, Failure::unreadable(too_large));
        };
        Next::Invoked(Invocation::new(context, event))
    }

    /// The request that answers the invocation `id` with `answer`. Where
    /// the answer holds a secret, the body is sealed, so the request shows
    /// it by its length alone.
    #[must_use]
    pub fn answer(&self, id: &RequestId, answer: &SecretText) -> Request {
        let url = format!("{}/invocation/{id}/response", self.base);
        let request = Request::new(Method::Post, SecretText::plain(url));
        let body = answer.expose().as_bytes().to_vec();
        if answer.holds_secret() {
            request.sealed_body(body)
        } else {
            request.body(body)
        }
    }

    /// The request that answers the invocation `id` with `failure`.
    #[must_use]
    pub fn failure(&self, id: &RequestId, failure: &Failure) -> Request {
        failed(format!("{}/invocation/{id}/error", self.base), failure)
    }

    /// The request that tells Lambda the function could not start, for
    /// `failure`. The runtime takes no invocation after it, and ends.
    #[must_use]
    pub fn init_failure(&self, failure: &Failure) -> Request {
        failed(format!("{}/init/error", self.base), failure)
    }
}

/// The request to `url` that says `failure`: its JSON as the body, and its
/// kind in `Lambda-Runtime-Function-Error-Type` too, where a header can
/// carry it. Lambda takes the body alone as well, so a kind no header can
/// carry is not a request that cannot be sent.
fn failed(url: String, failure: &Failure) -> Request {
    let mut request = Request::new(Method::Post, SecretText::plain(url))
        .header("Content-Type", SecretText::plain("application/json"));
    if Headers::unwritable(ERROR_TYPE, failure.kind()).is_none() {
        request = request.header(ERROR_TYPE, SecretText::plain(failure.kind()));
    }
    request.body(failure.written())
}

/// The value of the header `name`, where `headers` has one.
fn header(headers: &Headers, name: &str) -> Option<String> {
    headers
        .get(name)
        .map(|value| value.expose().as_str().to_owned())
}

/// The moment `text` names in milliseconds since the epoch, where it names
/// one: digits alone, no sign.
fn moment(text: &str) -> Option<Timestamp> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let milliseconds: i64 = text.parse().ok()?;
    Timestamp::from_millisecond(milliseconds).ok()
}

/// What a runtime does after it asked for the next invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// Hand the invocation to the function, and answer with what it says.
    Invoked(Invocation),
    /// Answer the invocation with the failure, since it could not be read.
    Unanswerable(RequestId, Failure),
    /// Ask again: the wait ended with nothing.
    Again,
    /// Stop: the runtime API is gone, or broken.
    Stop(RunError),
}

/// What the runtime API said to an answer or a failure given to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Given {
    /// It took it.
    Accepted,
    /// It refused it with this status, as one too large is refused, and the
    /// invocation is still to be answered: with a failure, where the
    /// answer was refused.
    Refused(u16),
    /// It could not be reached; the next request for an invocation says
    /// whether it is gone.
    Lost(HttpError),
}

impl Given {
    /// What `answered`, the runtime API's answer to an answer or a failure,
    /// says: a success is taken, a `5xx` stops the runtime, and any other
    /// status is a refusal of that one answer.
    ///
    /// # Errors
    ///
    /// [`RunError::Refused`] where the runtime API answered with an error of
    /// its own, which Lambda's documentation asks a runtime to exit on.
    pub fn of(answered: Result<Response, HttpError>) -> Result<Self, RunError> {
        match answered {
            Err(error) => Ok(Self::Lost(error)),
            Ok(response) if response.succeeded() => Ok(Self::Accepted),
            Ok(response) if response.status >= 500 => Err(RunError::Refused(response.status)),
            Ok(response) => Ok(Self::Refused(response.status)),
        }
    }
}

#[cfg(test)]
mod tests;
