//! An answer as it is kept for a key, and given again.

use std::borrow::Cow;

use http::header::HeaderName;
use http::request::Parts;
use http::{HeaderValue, StatusCode};
#[cfg(feature = "problem")]
use lunarlight_problem::Problem;
use lunarlight_store::Begun;

use super::IdempotencyRefused;
use crate::answer::{Answer, Answered, Outcome, Response};
use crate::forms::Forms;
#[cfg(feature = "compression")]
use crate::packed::left_plain;
use crate::reader::{Reader, Reading};
use crate::refusal::Refusal;

/// The headers of an answer that are left out of what is kept of it: the
/// cookies it sets, which are one browser's once, and what says of one
/// connection or of the moment it was sent.
pub(super) const LEFT_OUT: [&str; 7] = [
    "set-cookie",
    "connection",
    "content-length",
    "date",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

/// The response `answered` is, or is written as by `writing`: none of a refusal and a
/// problem where that is not known.
pub(super) fn written_as<'a>(
    answered: &'a Answered,
    writing: Option<&Writing>,
) -> Option<Cow<'a, Response>> {
    match (&answered.0, writing) {
        (Outcome::Response(response), _) => Some(Cow::Borrowed(response)),
        (_, None) => None,
        (Outcome::Refused(refusal), Some(writing)) => Some(Cow::Owned(writing.refusal(refusal))),
        #[cfg(feature = "problem")]
        (Outcome::Problem(problem), Some(writing)) => Some(Cow::Owned(writing.problem(problem))),
    }
}

/// How the pipeline will write what a request is refused, for it to be kept so.
pub(super) struct Writing {
    forms: Forms,
    reader: Option<Reading>,
    /// The request, where the application writes its own refusals.
    head: Option<Parts>,
}

impl Writing {
    /// How a refusal of the request of `parts` is written.
    pub(super) fn of(parts: &Parts) -> Option<Self> {
        let forms = parts.extensions.get::<Forms>().cloned();
        forms.map(|forms| Self {
            reader: Reading::of(parts),
            head: forms.writer.as_ref().map(|_| parts.clone()),
            forms,
        })
    }

    /// Who reads it, where that is known.
    fn reader(&self) -> Option<&dyn Reader> {
        self.reader.as_ref().map(|reading| &*reading.0)
    }

    /// The response `refusal` is written as.
    fn refusal(&self, refusal: &Refusal) -> Response {
        let (reader, head) = (self.reader(), self.head.as_ref());
        self.forms.refusal(refusal, reader, head).0
    }

    /// The response `problem` is written as.
    #[cfg(feature = "problem")]
    fn problem(&self, problem: &Problem) -> Response {
        self.forms.problem(problem, self.reader()).0
    }
}

/// `response` as bytes: its status, each header that is kept as its name, a
/// `:` and its value, a line each, an empty line, and its body. No name holds
/// a `:` and no value a line feed.
pub(super) fn written(response: &Response) -> Vec<u8> {
    let mut bytes = response.status().as_str().as_bytes().to_vec();
    for (name, value) in response.headers() {
        if !LEFT_OUT.contains(&name.as_str()) && !value.is_sensitive() {
            bytes.push(b'\n');
            bytes.extend(name.as_str().as_bytes());
            bytes.push(b':');
            bytes.extend(value.as_bytes());
        }
    }
    bytes.extend(b"\n\n");
    bytes.extend(response.body());
    bytes
}

/// The response `bytes` are, or `None` where they are not one [`written`]
/// here.
pub(super) fn read(bytes: &[u8]) -> Option<Response> {
    let end = bytes.windows(2).position(|pair| pair == b"\n\n")?;
    let (head, body) = bytes.split_at(end);
    let mut lines = head.split(|byte| *byte == b'\n');
    let status = StatusCode::from_bytes(lines.next()?).ok()?;
    let mut response = Response::new(body.get(2..)?.to_vec());
    #[cfg(feature = "compression")]
    left_plain(&mut response);
    *response.status_mut() = status;
    for line in lines {
        let colon = line.iter().position(|byte| *byte == b':')?;
        let (name, value) = line.split_at(colon);
        let name = HeaderName::from_bytes(name).ok()?;
        let value = HeaderValue::from_bytes(value.get(1..)?).ok()?;
        response.headers_mut().append(name, value);
    }
    Some(response)
}

/// The answer to a request that is not the first of its key, whose first
/// came to `told`.
pub(super) fn again(told: Begun) -> Answered {
    let (said, refused) = match told {
        Begun::Answered(said) => (said, IdempotencyRefused::Unkept),
        Begun::Broke(said) => (said, IdempotencyRefused::Broken),
        Begun::Busy { wait, .. } => return IdempotencyRefused::Busy { wait }.answer(),
        Begun::Other => return IdempotencyRefused::Reused.answer(),
        Begun::Full => return IdempotencyRefused::Full.answer(),
        Begun::Unkept => return IdempotencyRefused::Unkept.answer(),
        Begun::First(_) | Begun::Unsettled => return IdempotencyRefused::Unsettled.answer(),
    };
    read(&said).map_or_else(|| refused.answer(), Answer::answer)
}
