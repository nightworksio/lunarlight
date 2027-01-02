//! How an application writes what its handlers refuse: a refusal and a problem
//! made the response a client is sent.

use std::sync::Arc;

use http::header::{CONTENT_TYPE, RETRY_AFTER};
use http::request::Parts;
use http::{HeaderValue, StatusCode};
use lunarlight_http::media;
#[cfg(feature = "problem")]
use lunarlight_problem::{Problem, Wire};

use crate::answer::{Answered, Outcome, Response, allow, empty};
use crate::document;
use crate::panics::caught_at_once;
use crate::reader::{self, Reader, in_one};
use crate::refusal::Refusal;
use lunarlight_log::{Level, LogField, field};

/// What turns a refusal into the application's own problem, where it names
/// a code for it.
pub(crate) type Explainer = Arc<dyn Fn(&Refusal) -> Option<Answered> + Send + Sync>;

/// What writes a refusal's answer in the application's own way, where it
/// has one for it.
pub(crate) type Writer =
    Arc<dyn Fn(&Refusal, &Parts, Option<&dyn Reader>) -> Option<Response> + Send + Sync>;

/// The lines that say more of an answer than the request's own, each with
/// its level and the fields it has beside its text.
pub(crate) type Told = Vec<(Level, String, Vec<LogField>)>;

/// What an application writes a refusal and a problem by. It is cheap to hand
/// on: what gives an answer again keeps it as the pipeline writes it.
#[derive(Clone)]
pub(crate) struct Forms {
    /// Whether a refusal and a problem are written as a document.
    pub(crate) problems: bool,
    /// What turns a refusal into the application's own problem.
    pub(crate) explainer: Option<Explainer>,
    /// What writes a refusal's answer, asked before it is explained.
    pub(crate) writer: Option<Writer>,
    /// The form a problem is written in.
    #[cfg(feature = "problem")]
    pub(crate) wire: Arc<dyn Wire + Send + Sync>,
}

impl Forms {
    /// The response `outcome` is written as to `reader`, and what of it is
    /// logged beside the request's line: a refusal's kind and sentence,
    /// whatever answers it, and a problem's code, what happened and its
    /// detail. `head` is the request as far as it came, where the application
    /// writes its own refusals.
    pub(crate) fn written(
        &self,
        outcome: Outcome,
        reader: Option<&dyn Reader>,
        head: Option<&Parts>,
    ) -> (Response, Told) {
        match outcome {
            Outcome::Response(response) => (response, Told::new()),
            Outcome::Refused(refusal) => self.refusal(&refusal, reader, head),
            #[cfg(feature = "problem")]
            Outcome::Problem(problem) => self.problem(&problem, reader),
        }
    }

    /// The response `refusal` is written as, its own headers in it, and what
    /// of it is logged.
    pub(crate) fn refusal(
        &self,
        refusal: &Refusal,
        reader: Option<&dyn Reader>,
        head: Option<&Parts>,
    ) -> (Response, Told) {
        let (mut response, beside) = self.refused(refusal, reader, head);
        headed(&mut response, refusal);
        let line = format!("refused as {}: {}", refusal.kind(), refusal.detailed());
        let kind = field("error.type", refusal.kind()).said();
        let mut told = vec![(level(refusal.status()), line, vec![kind])];
        told.extend(beside);
        (response, told)
    }

    /// The response `problem` is written as, and what of it is logged.
    #[cfg(feature = "problem")]
    pub(crate) fn problem(
        &self,
        problem: &Problem,
        reader: Option<&dyn Reader>,
    ) -> (Response, Told) {
        let status =
            StatusCode::from_u16(problem.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let mut response = if self.problems {
            let told = reader.and_then(|reader| in_one(reader, |say| problem.translated(say)));
            match told {
                Some(told) => {
                    let response = self.wired(status, &told.text);
                    in_language(response, &told, told.text.is_told_whole())
                }
                None => self.wired(status, problem),
            }
        } else {
            empty(status)
        };
        if let Some(wait) = problem.retry_after()
            && let Ok(value) = HeaderValue::from_str(&wait.as_secs().to_string())
        {
            response.headers_mut().insert(RETRY_AFTER, value);
        }
        let told = match problem.detail() {
            Some(detail) => format!("{problem} ({detail})"),
            None => problem.to_string(),
        };
        let code = field("error.type", problem.code().as_str()).said();
        (response, vec![(level(status), told, vec![code])])
    }

    /// A response of `status` whose body is `problem` in the application's
    /// form.
    #[cfg(feature = "problem")]
    fn wired(&self, status: StatusCode, problem: &Problem) -> Response {
        let mut response = empty(status);
        *response.body_mut() = self.wire.document(problem).into_bytes();
        if let Ok(media) = HeaderValue::from_str(self.wire.media()) {
            response.headers_mut().insert(CONTENT_TYPE, media);
        }
        response
    }

    /// The response `refusal` is written as, before its own headers are
    /// put in it, and what is logged beside its line: as the application
    /// writes it, else as the problem the application names a code for,
    /// else as a problem of no code. One of the application's that panics
    /// writes nothing, and the next is asked.
    fn refused(
        &self,
        refusal: &Refusal,
        reader: Option<&dyn Reader>,
        head: Option<&Parts>,
    ) -> (Response, Told) {
        let mut told = Told::new();
        let writer = self.writer.as_ref().zip(head);
        let own = asked(
            || writer.and_then(|(write, head)| write(refusal, head, reader)),
            &mut told,
        );
        if let Some(response) = own {
            return (response, told);
        }
        let own = self.explainer.as_ref();
        let explained = asked(|| own.and_then(|explain| explain(refusal)), &mut told);
        if let Some(explained) = explained {
            let (response, beside) = self.written(explained.0, reader, head);
            told.extend(beside);
            return (response, told);
        }
        let status = refusal.status();
        let response = if self.problems {
            let spoken =
                reader.and_then(|reader| in_one(reader, |say| document::words(refusal, say)));
            let words = spoken.as_ref().map(|spoken| &spoken.text);
            let response = problem_json(status, document::blank(refusal, words));
            match &spoken {
                Some(told) => in_language(response, told, told.text.title.is_some()),
                None => response,
            }
        } else {
            empty(status)
        };
        (response, told)
    }
}

/// What `ask` answers of a refusal, a function of the application's, or
/// nothing where it panicked, which is `told`.
fn asked<T>(ask: impl FnOnce() -> Option<T>, told: &mut Told) -> Option<T> {
    caught_at_once(ask).unwrap_or_else(|panic| {
        told.push((Level::Error, panic.line(), Vec::new()));
        None
    })
}

/// `response` with the headers `refusal` carries: the `Allow` of a `405`,
/// the `Retry-After` of a rate limit's, and what a feature crate's refusal
/// adds, such as a challenge, each in place of any the application wrote
/// of its name. A client needs each to know what to send next, so whatever
/// writes the refusal, none is lost and none is answered twice.
fn headed(response: &mut Response, refusal: &Refusal) {
    allow(response, refusal.allowed());
    if let Some(seconds) = refusal.retry_after()
        && let Ok(value) = HeaderValue::from_str(&seconds.to_string())
    {
        response.headers_mut().insert(RETRY_AFTER, value);
    }
    if let Some(headers) = refusal.headers() {
        // Each name goes once, before any of its values is put in: a refusal
        // may name two challenges, which are two values of one name.
        for name in headers.keys() {
            response.headers_mut().remove(name);
        }
        for (name, value) in headers {
            response.headers_mut().append(name.clone(), value.clone());
        }
    }
    for (name, value) in refusal.asks() {
        response.headers_mut().insert(
            http::HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
}

/// `response`, said to be in the language it was `told` in where that is so of
/// the `whole` of it.
fn in_language<T>(mut response: Response, told: &reader::Told<T>, whole: bool) -> Response {
    response
        .headers_mut()
        .extend(told.header().filter(|_| whole));
    response
}

/// A response of `status` whose body is the problem document `document`.
fn problem_json(status: StatusCode, document: String) -> Response {
    let mut response = empty(status);
    *response.body_mut() = document.into_bytes();
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(media::PROBLEM));
    response
}

/// How much an answer of `status` matters in the log: one of a fault of the
/// application's is an error, and any other a request's own.
pub(crate) fn level(status: StatusCode) -> Level {
    if status.is_server_error() {
        Level::Error
    } else {
        Level::Info
    }
}
