//! The answer a test hands a flow, the header it reads of what was asked
//! and the list of all of them, why a request was refused, the step a flow takes, a flow driven over
//! answers scripted in turn, and a flow that asks for pages in turn.
//!
//! A test of a flow hands it answers and reads what it asked, and each
//! crate's tests wrote the same few lines for both, and the same loop that
//! hands a flow each answer in turn and keeps each request it asks for.
//! They are here once.

use std::fmt;
use std::marker::PhantomData;

use lunarlight_http::{Flow, Headers, HttpError, Method, Request, Response, Step, UnansweredKind};
use lunarlight_secret::SecretText;

/// An answer of `status` with `headers`, as a server sends them, and
/// `body`, whether it is held as text or as bytes.
#[must_use]
pub fn response(status: u16, headers: &[(&str, &str)], body: impl AsRef<[u8]>) -> Response {
    let body = body.as_ref().to_vec();
    Response::new(status, Headers::received(headers.iter().copied()), body)
}

/// The value of the header `name` of `request`, exposed for the test to
/// compare, where it has one.
#[must_use]
pub fn header(request: &Request, name: &str) -> Option<String> {
    request
        .headers
        .get(name)
        .map(|value| value.expose().to_string())
}

/// Every header of `headers` as `Name: value`, in their order and exposed
/// for the test to compare: what a test of a request expects to be sent
/// and nothing beside, and how a vector writes the headers of one.
#[must_use]
pub fn headers(headers: &Headers) -> Vec<String> {
    headers
        .iter()
        .map(|(name, value)| format!("{name}: {}", value.expose().as_str()))
        .collect()
}

/// Why a request came to `sent`, where it was refused: the reason of its
/// error, as a policy that judges a request before it is sent refuses it.
/// Nothing where it was not refused. An error of another kind, which no
/// refusal is, is told by its kind's name before its reason, `broken, not
/// refused: reset`, so it equals no reason a test expects of a refusal.
#[must_use]
pub fn refusal<T>(sent: Result<T, HttpError>) -> Option<String> {
    sent.err().map(|failed| match failed.unanswered() {
        UnansweredKind::Refused => failed.reason().to_owned(),
        other => format!("{}, not refused: {}", other.name(), failed.reason()),
    })
}

/// The request `step` sends, where the flow asks for more. A test that
/// expects a request says so where it takes this, so a flow that is done
/// too soon fails there.
#[must_use]
pub fn sent<T>(step: Step<T>) -> Option<Request> {
    match step {
        Step::Send(request) => Some(request),
        Step::Done(_) => None,
    }
}

/// What `step` found, where the flow is done. A test that expects the end
/// says so where it takes this, so a flow that asks for more fails there.
#[must_use]
pub fn done<T>(step: Step<T>) -> Option<T> {
    match step {
        Step::Done(found) => Some(found),
        Step::Send(_) => None,
    }
}

/// What came of a flow driven over answers given in turn, as [`driven`]
/// drives one: each request it asked for, in order, and what it came to.
#[derive(Debug)]
#[non_exhaustive]
pub struct Driven<T, E> {
    /// Each request the flow asked for, the first among them, in order.
    pub sent: Vec<Request>,
    /// What it found or why it failed, or nothing where it asked for more
    /// than it was answered.
    pub came: Option<Result<T, E>>,
}

/// `flow` driven by hand, as a client that sends in its own way drives one:
/// started, and handed the next of `answers` for each request it asks for,
/// until it is done, it fails or the answers run out.
///
/// The answers are borrowed, so a test of several flows over one service
/// hands each the same answers, and each takes up where the one before it
/// stopped; what is left is the test's to read.
///
/// ```
/// use lunarlight_http::HttpError;
/// use lunarlight_testkit::exchange::{Each, driven, response};
///
/// let mut flow = Each::<HttpError>::new(["https://api.example/a", "https://api.example/b"]);
/// let mut answers = [response(200, &[], ""), response(404, &[], "")].into_iter();
/// let ran = driven(&mut flow, &mut answers);
/// assert_eq!(ran.sent.len(), 2);
/// assert_eq!(ran.came.unwrap().unwrap(), [200, 404]);
/// ```
pub fn driven<F: Flow>(
    flow: &mut F,
    answers: &mut impl Iterator<Item = Response>,
) -> Driven<F::Output, F::Error> {
    let mut sent = vec![flow.start()];
    for response in answers {
        match flow.answer(response) {
            Ok(Step::Send(next)) => sent.push(next),
            Ok(Step::Done(found)) => {
                return Driven {
                    sent,
                    came: Some(Ok(found)),
                };
            }
            Err(error) => {
                return Driven {
                    sent,
                    came: Some(Err(error)),
                };
            }
        }
    }
    Driven { sent, came: None }
}

/// A flow that asks for each of its URLs in turn with `GET`, and finds the
/// status each was answered with: for the test of what wraps a flow, such
/// as a session, which sees each request it asks for and each answer.
///
/// It never fails of itself, so its error is whatever the test names: the
/// error of what wraps it. With no URL it asks for the empty one.
pub struct Each<E> {
    urls: Vec<String>,
    found: Vec<u16>,
    error: PhantomData<fn() -> E>,
}

impl<E> Each<E> {
    /// A flow asking for each of `urls` in turn.
    #[must_use]
    pub fn new<U: Into<String>>(urls: impl IntoIterator<Item = U>) -> Self {
        Self {
            urls: urls.into_iter().map(Into::into).collect(),
            found: Vec::new(),
            error: PhantomData,
        }
    }
}

impl<E> Flow for Each<E> {
    type Output = Vec<u16>;
    type Error = E;

    fn start(&mut self) -> Request {
        self.found.clear();
        get(self.urls.first().map_or("", String::as_str))
    }

    fn answer(&mut self, response: Response) -> Result<Step<Vec<u16>>, E> {
        self.found.push(response.status);
        Ok(match self.urls.get(self.found.len()) {
            Some(url) => Step::Send(get(url)),
            None => Step::Done(std::mem::take(&mut self.found)),
        })
    }
}

/// Its URLs and what it found so far: a test's own URLs, which hold no
/// credential.
impl<E> fmt::Debug for Each<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Each")
            .field("urls", &self.urls)
            .field("found", &self.found)
            .finish()
    }
}

/// A `GET` of `url`, written as plain text.
fn get(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}

#[cfg(test)]
mod tests {
    use lunarlight_http::Method;

    use super::*;

    #[test]
    fn an_answer_holds_its_status_its_headers_and_its_body() {
        let answer = response(201, &[("Location", "/a"), ("ETag", "\"1\"")], "made");
        assert_eq!(answer.status, 201);
        let headers: Vec<_> = answer
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.expose().to_string()))
            .collect();
        assert_eq!(
            headers,
            [("Location", "/a".to_owned()), ("ETag", "\"1\"".to_owned())]
        );
        assert_eq!(answer.body.as_deref(), Some(&b"made"[..]));
        assert_eq!(response(204, &[], Vec::new()).headers.iter().count(), 0);
    }

    #[test]
    fn a_header_is_read_where_the_request_has_it() {
        let mut request = Request::new(Method::Get, "https://a.example/".into());
        request.headers.add("Accept", "text/plain".into());
        assert_eq!(header(&request, "accept").as_deref(), Some("text/plain"));
        assert_eq!(header(&request, "Range"), None);
    }

    #[test]
    fn the_headers_are_listed_in_their_order_with_their_values_exposed() {
        let mut request = Request::new(Method::Get, "https://a.example/".into());
        assert_eq!(headers(&request.headers), Vec::<String>::new());
        request.headers.add(
            "X-Key",
            SecretText::secret(lunarlight_secret::Secret::new("k1".to_owned())),
        );
        request.headers.add("Accept", "text/plain".into());
        assert_eq!(
            headers(&request.headers),
            ["X-Key: k1", "Accept: text/plain"]
        );
        let answer = response(200, &[("ETag", "\"1\"")], "");
        assert_eq!(headers(&answer.headers), ["ETag: \"1\""]);
    }

    /// A flow that fails at its first answer.
    struct Refusing;

    impl Flow for Refusing {
        type Output = ();
        type Error = &'static str;

        fn start(&mut self) -> Request {
            get("https://a.example/")
        }

        fn answer(&mut self, _: Response) -> Result<Step<()>, &'static str> {
            Err("refused")
        }
    }

    #[test]
    fn a_flow_is_driven_until_it_is_done_fails_or_is_answered_no_more() {
        let urls = ["https://a.example/1", "https://a.example/2"];
        let mut answers = [
            response(200, &[], ""),
            response(201, &[], ""),
            response(202, &[], ""),
        ]
        .into_iter();
        let mut flow = Each::<String>::new(urls);
        let ran = driven(&mut flow, &mut answers);
        let asked: Vec<String> = ran
            .sent
            .iter()
            .map(|sent| sent.url.expose().to_string())
            .collect();
        assert_eq!(asked, urls);
        assert!(ran.sent.iter().all(|sent| sent.method == Method::Get));
        assert_eq!(ran.came, Some(Ok(vec![200, 201])));
        // What is left is the next flow's.
        let mut next = Each::<String>::new(["https://a.example/3"]);
        assert_eq!(driven(&mut next, &mut answers).came, Some(Ok(vec![202])));
        // A flow answered no more asks in vain.
        let short = driven(&mut Each::<String>::new(urls), &mut answers);
        assert_eq!((short.sent.len(), short.came), (1, None));
        // A flow that fails stops there.
        let mut two = [response(500, &[], ""), response(500, &[], "")].into_iter();
        let failed = driven(&mut Refusing, &mut two);
        assert_eq!((failed.sent.len(), failed.came), (1, Some(Err("refused"))));
        assert_eq!(two.count(), 1);
    }

    #[test]
    fn each_starts_over_and_asks_for_the_empty_url_where_it_has_none() {
        let mut flow = Each::<String>::new(["https://a.example/1", "https://a.example/2"]);
        assert_eq!(flow.start().url.expose().as_str(), "https://a.example/1");
        let _ = flow.answer(response(200, &[], ""));
        assert_eq!(
            format!("{flow:?}"),
            r#"Each { urls: ["https://a.example/1", "https://a.example/2"], found: [200] }"#
        );
        // Starting again starts over.
        flow.start();
        assert!(format!("{flow:?}").ends_with("found: [] }"));
        let next = sent(flow.answer(response(201, &[], "")).unwrap()).unwrap();
        assert_eq!(next.url.expose().as_str(), "https://a.example/2");
        let found = done(flow.answer(response(202, &[], "")).unwrap()).unwrap();
        assert_eq!(found, [201, 202]);
        let mut none = Each::<String>::new(Vec::<String>::new());
        assert_eq!(none.start().url.expose().as_str(), "");
        assert_eq!(
            done(none.answer(response(200, &[], "")).unwrap()),
            Some(vec![200])
        );
    }

    #[test]
    fn a_refusal_is_read_as_its_reason_and_an_answer_as_none() {
        let url = SecretText::plain("https://a.example/");
        let refused = HttpError::new(UnansweredKind::Refused, &url, "an internal address");
        assert_eq!(
            refusal::<()>(Err(refused)).as_deref(),
            Some("an internal address")
        );
        assert_eq!(refusal(Ok::<u8, HttpError>(1)), None);
    }

    #[test]
    fn an_error_of_another_kind_is_no_refusal() {
        let url = SecretText::plain("https://a.example/");
        let broken = HttpError::new(UnansweredKind::Broken, &url, "reset");
        assert_eq!(
            refusal::<()>(Err(broken)).as_deref(),
            Some("broken, not refused: reset")
        );
    }

    #[test]
    fn a_step_is_taken_as_the_request_it_sends_or_what_it_found() {
        let request = || Request::new(Method::Get, "https://a.example/".into());
        let asking: Step<u8> = Step::Send(request());
        assert_eq!(
            sent(asking).map(|asked| asked.to_string()),
            Some(request().to_string())
        );
        assert!(sent(Step::Done(1)).is_none());
        assert_eq!(done(Step::Done(1)), Some(1));
        assert_eq!(done::<u8>(Step::Send(request())), None);
    }
}
