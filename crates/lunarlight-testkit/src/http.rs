//! A client that answers what a test scripted.

use std::fmt;
use std::time::Duration;

use lunarlight_http::{
    Headers, Http, HttpError, Method, Request, Response, Streamed, StreamedHttp, UnansweredKind,
};
use lunarlight_secret::SecretText;

use crate::StoppedTimer;
use crate::awaited::awaited;
use crate::script::{Script, ScriptError};
use crate::when::When;

/// The answer of `status` with `headers` and `body`, as a client hands one
/// over: the value of each header is held as a received one is.
#[must_use]
pub fn received(
    status: u16,
    headers: &[(&'static str, &str)],
    body: impl Into<Vec<u8>>,
) -> Response {
    Response::new(status, Headers::received(headers.iter().copied()), body)
}

/// An [`Http`] that answers the requests a test scripted, each once, and keeps
/// every request it was sent.
///
/// A request that was not scripted is refused, and the code under test may well
/// carry on after that. So a test ends with [`finish`](Self::finish), which
/// fails on it, or builds the client [`strays_answered`](Self::strays_answered)
/// where the refusal is what it tests. The workspace's rules hold every test
/// that makes one to do either.
///
/// A request no client sends, as [`Request::unsendable`] says, is refused as
/// every client refuses it, before anything is asked of the script, and is not
/// kept: a header that cannot be written fails in a test where it would fail in
/// production.
///
/// A service that is slow, says nothing or cannot be reached is scripted too,
/// for the code that has to give up on one: an answer can come
/// [late](Self::late) or [not at all](Self::silent), and a host can be
/// [out of reach](Self::unreached).
///
/// ```
/// use lunarlight_http::{Headers, Method, Response, UnansweredKind};
/// use lunarlight_testkit::ScriptedHttp;
///
/// let notes = "https://api.example/notes";
/// let http = ScriptedHttp::default()
///     .failing(Method::Get, notes, UnansweredKind::TimedOut)
///     .answering(Method::Get, notes, Response::new(200, Headers::new(), "[]"));
/// // What is tested is handed `&http` here, and asks twice.
/// # assert!(http.finish().is_err());
/// ```
#[derive(Debug, Default)]
pub struct ScriptedHttp(Script<Exchange, Request>);

struct Exchange {
    method: Method,
    url: SecretText,
    answer: Result<Response, UnansweredKind>,
    when: When,
}

impl fmt::Debug for Exchange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exchange")
            .field("method", &self.method)
            .field("url", &self.url.without_credentials())
            .field("answer", &self.answer)
            .field("when", &self.when)
            .finish()
    }
}

/// The request in a line, with its URL as an error shows it: without its
/// credentials, those that a test wrote as plain text among them. That takes the
/// whole query, so the names in it are told apart from their values.
fn shown(method: Method, url: &SecretText) -> String {
    let error = HttpError::new(UnansweredKind::Refused, url, "");
    let mut shown = format!("{method} {}", error.url());
    let redacted = url.redacted();
    let query = redacted.split_once('?').map_or("", |(_, query)| query);
    let names = query.split('&').filter_map(|pair| pair.split_once('='));
    let names: Vec<&str> = names.map(|(name, _)| name).collect();
    if !names.is_empty() {
        shown.push_str(" with ");
        shown.push_str(&names.join(", "));
    }
    shown
}

impl ScriptedHttp {
    /// The client, which also answers a request to `url` with `response`.
    #[must_use]
    pub fn answering(self, method: Method, url: impl Into<SecretText>, response: Response) -> Self {
        self.with(method, url.into(), Ok(response))
    }

    /// The client, which also leaves a request to `url` `unanswered`.
    #[must_use]
    pub fn failing(
        self,
        method: Method,
        url: impl Into<SecretText>,
        unanswered: UnansweredKind,
    ) -> Self {
        self.with(method, url.into(), Err(unanswered))
    }

    /// The client, which also answers a request to `url` with `response`, once
    /// `timer` has waited `after`.
    ///
    /// The request is sent when it is asked for, and the answer is on its way
    /// from then on: a caller that gives up first gives up on a request that
    /// may well have arrived.
    #[must_use]
    pub fn late(
        self,
        method: Method,
        url: impl Into<SecretText>,
        response: Response,
        after: Duration,
        timer: &StoppedTimer,
    ) -> Self {
        let when = When::After(after, timer.clone());
        self.with_when(method, url.into(), Ok(response), when)
    }

    /// The client, which takes a request to `url` and never answers it: a host
    /// that took the connection and says nothing, or never finishes taking it.
    ///
    /// Nothing ends the wait but the caller giving up, so a test of one is a
    /// test of the caller's own deadline, run on a [`StoppedTimer`].
    #[must_use]
    pub fn silent(self, method: Method, url: impl Into<SecretText>) -> Self {
        let never = Err(UnansweredKind::TimedOut);
        self.with_when(method, url.into(), never, When::Never)
    }

    /// The client, which never connects to the host of `url`, so the request
    /// does not leave: [`UnansweredKind::Unconnected`], at once.
    ///
    /// The one failure after which a request that must not be made twice may
    /// be made again, since it provably never arrived.
    #[must_use]
    pub fn unreached(self, method: Method, url: impl Into<SecretText>) -> Self {
        self.failing(method, url, UnansweredKind::Unconnected)
    }

    /// The client, which refuses a request it was not scripted to answer as
    /// it always does, and lets it pass at [`finish`](Self::finish): for a
    /// test of what the code does with that refusal, which looks at what
    /// came of it. A request that was scripted and not sent still fails it.
    #[must_use]
    pub fn strays_answered(self) -> Self {
        self.0.answer_strays();
        self
    }

    fn with(
        self,
        method: Method,
        url: SecretText,
        answer: Result<Response, UnansweredKind>,
    ) -> Self {
        self.with_when(method, url, answer, When::Now)
    }

    fn with_when(
        self,
        method: Method,
        url: SecretText,
        answer: Result<Response, UnansweredKind>,
        when: When,
    ) -> Self {
        let exchange = Exchange {
            method,
            url,
            answer,
            when,
        };
        self.0.plan(shown(method, &exchange.url), exchange);
        self
    }

    /// Every request it was sent, in order.
    #[must_use]
    pub fn sent(&self) -> Vec<Request> {
        self.0.asked()
    }

    /// Whether it was sent each request that was scripted and no other.
    ///
    /// # Errors
    ///
    /// Each request that was one and not the other, without its secrets.
    pub fn finish(&self) -> Result<(), ScriptError> {
        self.0.finish()
    }

    /// The answer to `request`, and when it comes.
    fn answer(&self, request: Request) -> (Result<Response, HttpError>, When) {
        if let Some(refused) = request.unsendable() {
            return (Err(refused), When::Now);
        }
        let (method, url, most) = (request.method, request.url.clone(), request.reads());
        let refused = |why| {
            (
                Err(HttpError::new(UnansweredKind::Refused, &url, why)),
                When::Now,
            )
        };
        let is = |one: &Exchange| one.method == method && one.url.expose() == url.expose();
        match self.0.take(shown(method, &url), request, is) {
            Some(Exchange { answer, when, .. }) => (
                answer
                    .map(|response| response.within(most))
                    .map_err(|unanswered| HttpError::new(unanswered, &url, "the test says so")),
                when,
            ),
            None => refused("the test scripted no answer to it"),
        }
    }
}

impl Http for ScriptedHttp {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let (answer, when) = awaited(|| self.answer(request)).await;
        when.come().await;
        answer
    }
}

/// Each answer as it is scripted, its body in one piece.
impl StreamedHttp for ScriptedHttp {
    async fn stream(&self, request: Request) -> Result<Streamed, HttpError> {
        self.send(request).await.map(Streamed::from)
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::Poll;

    use lunarlight_clock::{Clock, Timer};
    use lunarlight_http::Headers;
    use lunarlight_secret::Secret;

    use super::*;
    use crate::StoppedClock;
    use crate::testing::{finished, first};
    use lunarlight_port::poll_once;

    const NOTES: &str = "https://api.example/notes";

    fn answer(body: &str) -> Response {
        Response::new(200, Headers::new(), body)
    }

    fn get(url: &str) -> Request {
        Request::new(Method::Get, url.into())
    }

    #[test]
    fn each_scripted_request_is_answered_once_and_kept() {
        let http = ScriptedHttp::default()
            .failing(Method::Get, NOTES, UnansweredKind::TimedOut)
            .answering(Method::Get, NOTES, answer("[]"))
            .answering(Method::Post, NOTES, answer("{}"));
        let post = Request::new(Method::Post, NOTES.into()).body("note");
        assert_eq!(finished(http.send(post.clone())), Ok(answer("{}")));
        let failed = finished(http.send(get(NOTES))).unwrap_err();
        assert_eq!(failed.unanswered(), UnansweredKind::TimedOut);
        assert_eq!(finished(http.send(get(NOTES))), Ok(answer("[]")));
        assert_eq!(http.finish(), Ok(()));
        assert_eq!(http.sent(), [post, get(NOTES), get(NOTES)]);
        let refused = finished(http.send(get(NOTES))).unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused);
        assert_eq!(refused.reason(), "the test scripted no answer to it");
    }

    #[test]
    fn what_strayed_is_shown_without_its_secrets() {
        let token = "tok-4f9a";
        let signed = SecretText::plain("https://api.example/bot").and_secret(Secret::new(token));
        let http = ScriptedHttp::default()
            .answering(Method::Put, signed.clone().and("/unused"), answer(""))
            .answering(
                Method::Get,
                format!("{NOTES}?page=2&api_key={token}"),
                answer(""),
            );
        finished(http.send(Request::new(Method::Put, signed.and("/asked")))).unwrap_err();
        let strayed = http.finish().unwrap_err();
        assert_eq!(strayed.kind(), "strayed");
        assert_eq!(
            strayed.to_string(),
            "what was asked is not what was scripted\n\
             - asked, and not scripted: PUT https://api.example/bot[REDACTED]/asked\n\
             - scripted, and not asked: PUT https://api.example/bot[REDACTED]/unused\n\
             - scripted, and not asked: GET https://api.example/notes?[REDACTED] with page, api_key"
        );
        assert_eq!(format!("{strayed:?}"), strayed.to_string());
        assert!(!format!("{http:?}").contains(token));
    }

    #[test]
    fn an_exchange_is_shown_without_what_its_url_asks() {
        let exchange = Exchange {
            method: Method::Get,
            url: SecretText::plain(format!("{NOTES}?token=given")),
            answer: Err(UnansweredKind::TimedOut),
            when: When::Now,
        };
        assert_eq!(
            format!("{exchange:?}"),
            "Exchange { method: Get, url: \"https://api.example/notes?[REDACTED]\", \
             answer: Err(TimedOut), when: Now }"
        );
    }

    #[test]
    fn one_request_that_is_missing_or_too_many_is_enough_to_fail() {
        let unused = ScriptedHttp::default().answering(Method::Get, NOTES, answer(""));
        assert!(unused.finish().is_err());
        let unexpected = ScriptedHttp::default();
        finished(unexpected.send(get(NOTES))).unwrap_err();
        assert!(unexpected.finish().is_err());
    }

    #[test]
    fn a_stray_the_test_lets_be_refused_does_not_fail_it() {
        let http = ScriptedHttp::default().strays_answered();
        let refused = finished(http.send(get(NOTES))).unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused);
        assert_eq!(http.sent(), [get(NOTES)]);
        assert_eq!(http.finish(), Ok(()));
        let unused = ScriptedHttp::default()
            .answering(Method::Post, NOTES, answer(""))
            .strays_answered();
        finished(unused.send(get(NOTES))).unwrap_err();
        assert_eq!(
            unused.finish().unwrap_err().to_string(),
            "what was asked is not what was scripted\n\
             - scripted, and not asked: POST https://api.example/notes"
        );
    }

    /// The port's promises about what a request says of itself.
    #[test]
    fn a_request_is_kept_to_its_length_and_its_addresses() {
        let http = ScriptedHttp::default()
            .answering(Method::Get, NOTES, answer("1234"))
            .answering(Method::Get, NOTES, answer("1234"));
        let long = finished(http.send(get(NOTES).at_most(3))).unwrap();
        assert_eq!(long.body, None);
        let mut held = get(NOTES);
        held.addresses = Some(vec![]);
        let refused = finished(http.send(held.clone())).unwrap_err();
        assert_eq!(Some(refused), held.unsendable());
        assert_eq!(http.sent().len(), 1, "it was not sent");
        held.addresses = Some(vec![[192, 0, 2, 1].into()]);
        assert_eq!(finished(http.send(held)), Ok(answer("1234")));
        assert_eq!(http.finish(), Ok(()));
    }

    #[test]
    fn a_request_with_a_header_no_client_writes_is_refused_as_every_client_refuses_it() {
        let http = ScriptedHttp::default();
        for unsent in [
            get(NOTES).identified("bot\n1"),
            get(NOTES).header("X-Id", SecretText::secret(Secret::new("a\r\nb".to_owned()))),
            get(NOTES).header("X Id", SecretText::plain("1")),
            get(NOTES).identified(" bot"),
        ] {
            let refused = finished(http.send(unsent.clone())).unwrap_err();
            assert_eq!(Some(refused), unsent.unsendable(), "{unsent}");
        }
        assert_eq!(http.sent(), [], "none was sent");
        // Set in place of the one refused, the header leaves the refusal,
        // as every language holds it.
        let mended = get(NOTES)
            .identified("bot\n1")
            .replacing("User-Agent", SecretText::plain("bot"));
        let refused = finished(http.send(mended.clone())).unwrap_err();
        assert_eq!(Some(refused), mended.unsendable(), "{mended}");
        assert_eq!(http.sent(), [], "none was sent");
        assert_eq!(http.finish(), Ok(()), "nor asked of the script");
    }

    #[test]
    fn a_late_answer_comes_once_its_wait_has_passed() {
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let http = ScriptedHttp::default().late(
            Method::Get,
            NOTES,
            answer("[]"),
            Duration::from_secs(30),
            &timer,
        );
        let mut sent = pin!(http.send(get(NOTES)));
        assert_eq!(poll_once(sent.as_mut()), Poll::Pending);
        assert_eq!(http.sent(), [get(NOTES)], "it was sent, and is on its way");
        clock.advance(Duration::from_secs(29));
        assert_eq!(poll_once(sent.as_mut()), Poll::Pending);
        clock.advance(Duration::from_secs(1));
        assert_eq!(poll_once(sent.as_mut()), Poll::Ready(Ok(answer("[]"))));
        assert_eq!(http.finish(), Ok(()));
    }

    #[test]
    fn a_deadline_shorter_than_the_wait_is_what_answers() {
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let late = Duration::from_secs(30);
        let http = ScriptedHttp::default()
            .late(Method::Get, NOTES, answer("[]"), late, &timer)
            .silent(Method::Post, NOTES)
            .late(Method::Get, NOTES, answer("[]"), late, &timer);
        for request in [get(NOTES), Request::new(Method::Post, NOTES.into())] {
            let deadline = timer.sleep(Duration::from_secs(10));
            let raced = finished(timer.run(first(http.send(request), deadline)));
            assert_eq!(raced, None, "the deadline came first");
        }
        assert_eq!(clock.now().as_second(), 20);
        let deadline = timer.sleep(Duration::from_secs(60));
        let raced = finished(timer.run(first(http.send(get(NOTES)), deadline)));
        assert_eq!(raced, Some(Ok(answer("[]"))), "the answer came first");
        assert_eq!(clock.now().as_second(), 50);
        assert_eq!(http.finish(), Ok(()));
    }

    #[test]
    fn an_answer_is_streamed_as_it_is_scripted() {
        let http = ScriptedHttp::default()
            .answering(Method::Get, NOTES, answer("[1]"))
            .answering(Method::Get, NOTES, answer("[1]"))
            .unreached(Method::Get, NOTES);
        let mut streamed = finished(http.stream(get(NOTES))).unwrap();
        assert_eq!(streamed.head().status, 200);
        assert_eq!(finished(streamed.piece()), Ok(Some(b"[1]".to_vec())));
        assert_eq!(finished(streamed.piece()), Ok(None));
        let mut long = finished(http.stream(get(NOTES).at_most(2))).unwrap();
        assert_eq!(finished(long.piece()).unwrap_err().kind(), "too_long");
        let failed = finished(http.stream(get(NOTES))).unwrap_err();
        assert_eq!(failed.unanswered(), UnansweredKind::Unconnected);
        assert_eq!(http.finish(), Ok(()));
    }

    #[test]
    fn a_silent_host_never_answers() {
        let http = ScriptedHttp::default().silent(Method::Get, NOTES);
        let mut sent = pin!(http.send(get(NOTES)));
        for _ in 0..100 {
            assert_eq!(poll_once(sent.as_mut()), Poll::Pending);
        }
        assert_eq!(http.sent(), [get(NOTES)]);
        assert_eq!(http.finish(), Ok(()));
    }

    #[test]
    fn an_unreached_host_is_one_the_request_never_left_for() {
        let http = ScriptedHttp::default().unreached(Method::Post, NOTES);
        let post = Request::new(Method::Post, NOTES.into());
        let failed = finished(http.send(post)).unwrap_err();
        assert_eq!(failed.unanswered(), UnansweredKind::Unconnected);
        assert!(failed.unanswered().unsent());
        assert_eq!(http.finish(), Ok(()));
    }

    #[test]
    fn a_request_nobody_waits_for_is_not_sent() {
        let http = ScriptedHttp::default();
        drop(http.send(get(NOTES)));
        assert_eq!(http.sent(), []);
        assert_eq!(http.finish(), Ok(()));
    }
}
