//! What every client does with the ways a service answers.

use std::fmt;
use std::time::Duration;

use lunarlight_egress::{Outward, Policy, Timeout};
use lunarlight_http::{Credential, Http, HttpError, Method, Request, Response, ShownHeaders};
use lunarlight_secret::{REDACTED, Secret, SecretText};

use super::Failure;

/// How long a service is waited for that never answers to the end. It is
/// some time, so the second that stands in for none is never taken.
const BRIEF: Timeout = match Timeout::new(Duration::from_millis(400)) {
    Ok(brief) => brief,
    Err(_) => Timeout::seconds::<1>(),
};

/// How long a service is waited for that answers at a pace too slow to
/// fill [`Policy::MOST_BODY_BYTES`] in it.
const BRIEFER: Timeout = match Timeout::new(Duration::from_millis(100)) {
    Ok(briefer) => briefer,
    Err(_) => Timeout::seconds::<1>(),
};

/// A body of a mebibyte, which is sent whole, and read up to.
const MEBIBYTE: usize = 1_048_576;

/// How a host reads a header's byte past ASCII. An adapter that is handed
/// the host's text and not its bytes cannot read it otherwise, so a suite
/// is told which reading its host makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderBytes {
    /// Each byte as the character of its own number, as Fetch reads it.
    Latin1,
    /// The bytes as UTF-8, and a byte that is no part of a character as
    /// U+FFFD, as workerd reads them.
    Utf8,
}

impl HeaderBytes {
    /// What the service's `X-Note` reads as: `caf` and the byte `0xE9`,
    /// which is `é` in Latin-1 and no character in UTF-8.
    const fn cafe(self) -> &'static str {
        match self {
            Self::Latin1 => "caf\u{e9}",
            Self::Utf8 => "caf\u{fffd}",
        }
    }
}

/// The client under test, and the service a [`http_conformance`] case asks.
pub trait HttpPeer {
    /// The client.
    type Client: Http;

    /// Why it makes no client under a policy.
    type Unmade: fmt::Display;

    /// The client under `policy`, whose names lead anywhere; nothing where its
    /// host has no timer to keep the policy's deadline by, and says so, which
    /// passes the case about one.
    ///
    /// # Errors
    ///
    /// Where it makes none under the policy for any other reason, which fails
    /// the case that asked.
    fn client(&self, policy: Policy) -> Result<Option<Self::Client>, Self::Unmade>;

    /// The URL of the service on this machine, without a slash at its end: one
    /// that answers each path as `lunarlight-egress`'s
    /// `tests/hosted/service.mjs` does, which is the one of every host's
    /// component of the test.
    fn service(&self) -> &str;

    /// How the client reads a header's byte past ASCII.
    fn reads(&self) -> HeaderBytes;
}

crate::suite! {
    /// What every [`Http`] that keeps a [`Policy`] does: it sends a request as
    /// it was given and reads its answer back, holds an answer's headers as
    /// the policy says they are shown, follows a redirect as often as the
    /// policy says and answers it otherwise, reads a body up to the most it
    /// may and no further, gives up on a service that keeps it waiting past
    /// its total, its idle or its deadline and on no other, and says of a
    /// request that got no answer why, and nothing of a secret in its URL.
    ///
    /// The service is on this machine, so each policy allows internal
    /// addresses: that one that does not is kept is each adapter's own test.
    /// A case goes on past a check that fails, so its failure names everything
    /// that is wrong, a line for each.
    pub fn http_conformance<P: HttpPeer>:
        a_request_is_sent_as_given_and_its_answer_read_back,
        an_answer_s_headers_are_shown_as_the_policy_says,
        a_redirect_is_followed_as_often_as_the_policy_says,
        a_body_is_bounded_and_a_service_is_waited_for_no_longer_than_it_may_be,
        a_request_is_given_up_on_at_its_deadline,
        a_request_that_gets_no_answer_says_why_and_shows_no_secret,
}

/// What came of a request, in one line.
pub(crate) fn came(answered: &Result<Response, HttpError>) -> String {
    match answered {
        Ok(response) => {
            let body = response.body.as_deref().map(String::from_utf8_lossy);
            let body = body.as_deref().unwrap_or("[too long]");
            format!("{} {body}", response.status)
        }
        Err(error) => error.unanswered().name().to_owned(),
    }
}

/// What a case found wrong so far, a line for each.
struct Checks<'p, P: HttpPeer> {
    peer: &'p P,
    wrong: Vec<String>,
}

impl<'p, P: HttpPeer> Checks<'p, P> {
    const fn of(peer: &'p P) -> Self {
        Self {
            peer,
            wrong: Vec::new(),
        }
    }

    /// The failure of everything that was wrong, or none.
    fn done(self) -> Result<(), Failure> {
        if self.wrong.is_empty() {
            Ok(())
        } else {
            Err(Failure::new(self.wrong.join("\n")))
        }
    }

    fn get(&self, path: &str) -> Request {
        let url = format!("{}/{path}", self.peer.service());
        Request::new(Method::Get, SecretText::plain(url))
    }

    /// The client under `policy`.
    fn client(&self, policy: Policy) -> Result<P::Client, Failure> {
        let client = self.peer.client(policy).map_err(Failure::new)?;
        client.ok_or_else(|| Failure::new("a policy of no deadline was said to have one"))
    }

    fn check(&mut self, what: &str, found: &str, expected: &str) {
        if found != expected {
            self.wrong
                .push(format!("{what}: {found:.200}, not {expected:.200}"));
        }
    }

    /// Checks what comes of `request`, sent with `client`.
    async fn sent(&mut self, client: &P::Client, request: Request, expected: &str) {
        let what = request.to_string();
        let answered = client.send(request).await;
        self.check(&what, &came(&answered), expected);
    }
}

/// The policy that allows the service's address, and is the standard one
/// otherwise.
fn internal() -> Policy {
    Policy::STANDARD.outward(Outward::InternalAllowed)
}

/// The policy that waits `total` for a request and reads as much as any policy
/// may.
fn within(total: Timeout) -> Policy {
    Policy {
        total: Some(total),
        body_most: Policy::MOST_BODY_BYTES,
        ..internal()
    }
}

async fn a_request_is_sent_as_given_and_its_answer_read_back<P: HttpPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let mut checks = Checks::of(peer);
    let client = checks.client(internal())?;
    // A token no header could carry is sent with none, which the
    // service's echo shows.
    let token = Credential::new(Secret::named("TOKEN", ["hunter", "2"].concat())).ok();
    for method in [Method::Post, Method::Put, Method::Patch, Method::Delete] {
        let request = Request {
            method,
            ..checks.get("echo?a=b%20c#part")
        };
        let request = token.iter().fold(request, Request::bearer);
        let answered = client.send(request.body("{}")).await;
        let said = format!("201 {method} /echo?a=b%20c Bearer hunter2 2 {{}}");
        checks.check("a request as given", &came(&answered), &said);
        let headers = answered
            .map(|response| response.headers)
            .unwrap_or_default();
        let header = |name| {
            let value = headers.get(name).map(|value| value.expose().to_string());
            value.unwrap_or_default()
        };
        checks.check("a header", &header("x-test"), "yes");
        // The service writes a byte past ASCII, which is read as the
        // host reads it.
        let cafe = peer.reads().cafe();
        checks.check("a header past ASCII", &header("x-note"), cafe);
    }
    let large = "a".repeat(MEBIBYTE);
    let request = Request {
        method: Method::Post,
        ..checks.get("echo")
    };
    let said = format!("201 POST /echo undefined 1048576 {large}");
    checks.sent(&client, request.body(large), &said).await;
    checks.sent(&client, checks.get("empty"), "204 ").await;
    checks.done()
}

async fn an_answer_s_headers_are_shown_as_the_policy_says<P: HttpPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let mut checks = Checks::of(peer);
    let named = ShownHeaders::NONE
        .with("X-Test")
        .map_err(|_| Failure::new("the suite names no header"))?;
    let client = checks.client(internal().showing(named))?;
    let answered = client.send(checks.get("echo")).await;
    let headers = answered
        .map(|response| response.headers)
        .unwrap_or_default();
    let header = |name| headers.get(name).map(ToString::to_string);
    for (what, name, shown) in [
        ("a header the policy shows", "x-test", "yes"),
        ("a header it does not show", "x-note", REDACTED),
    ] {
        checks.check(what, &header(name).unwrap_or_default(), shown);
    }
    checks.done()
}

async fn a_redirect_is_followed_as_often_as_the_policy_says<P: HttpPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let mut checks = Checks::of(peer);
    let client = checks.client(internal())?;
    let request = checks.get("moved");
    checks
        .sent(&client, request.clone(), "302 over there")
        .await;
    let following = checks.client(Policy {
        redirects: 1,
        ..internal()
    })?;
    let said = "201 GET /echo undefined 0 ";
    checks.sent(&following, request, said).await;
    checks.done()
}

async fn a_body_is_bounded_and_a_service_is_waited_for_no_longer_than_it_may_be<P: HttpPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let mut checks = Checks::of(peer);
    let client = checks.client(internal())?;
    for path in ["said", "unsaid"] {
        let request = checks.get(path);
        let whole = request.clone().at_most(12);
        checks.sent(&client, whole, "200 abcdefghijkl").await;
        checks
            .sent(&client, request.at_most(11), "200 [too long]")
            .await;
    }
    // A body announced as longer than is read is not read, so one that
    // breaks off before its end is too long, and no failure.
    let cut = checks.get("cut").at_most(11);
    checks.sent(&client, cut, "200 [too long]").await;
    // A `HEAD` is answered with the length a `GET`'s body would have,
    // and no body, which is not too long however little is read.
    let head = Request {
        method: Method::Head,
        ..checks.get("said")
    };
    checks.sent(&client, head.at_most(1), "200 ").await;
    // How often one was given up before, as the service may have been
    // asked by another suite.
    let left = client.send(checks.get("left")).await;
    let left: u32 = came(&left)
        .strip_prefix("200 ")
        .and_then(|count| count.parse().ok())
        .unwrap_or_default();
    let endless = checks.get("endless");
    let much = endless.at_most(MEBIBYTE);
    checks.sent(&client, much, "200 [too long]").await;

    let brief = checks.client(within(BRIEF))?;
    for path in ["silent", "dripping", "stalled"] {
        checks.sent(&brief, checks.get(path), "timed_out").await;
    }
    // Asked after the time the others took, so that the service has
    // noticed that the endless body was given up.
    let once_more = format!("200 {}", left.saturating_add(1));
    checks.sent(&client, checks.get("left"), &once_more).await;
    // It always has more to read, and is given up all the same. It comes
    // at a pace that cannot reach the ceiling within the time, so that
    // what ends it is the time, on a host of any speed.
    let brief = checks.client(within(BRIEFER))?;
    let torrent = checks.get("torrent").at_most(Policy::MOST_BODY_BYTES);
    checks.sent(&brief, torrent, "timed_out").await;
    // A waiting call has no total, and what never answers and what
    // stops between two parts are given up on at its idle all the same.
    let waiting = within(BRIEF).idle(BRIEF).without_total();
    let waiting = checks.client(waiting)?;
    for path in ["silent", "stalled"] {
        checks.sent(&waiting, checks.get(path), "timed_out").await;
    }
    // What keeps coming a part at a time is waited for past the idle,
    // as each part sets it again.
    let trickled = format!("200 {}", "a".repeat(40));
    checks
        .sent(&waiting, checks.get("trickling"), &trickled)
        .await;
    checks.done()
}

/// A deadline is over the whole, however the answer keeps coming: one that
/// ends by itself, and would be read to its end where the policy's deadline
/// were passed over, is given up on.
async fn a_request_is_given_up_on_at_its_deadline<P: HttpPeer>(peer: &P) -> Result<(), Failure> {
    let mut checks = Checks::of(peer);
    let made = peer.client(internal().deadline(BRIEF));
    let Some(client) = made.map_err(Failure::new)? else {
        return Ok(());
    };
    let trickling = checks.get("trickling");
    checks.sent(&client, trickling, "timed_out").await;
    checks.done()
}

async fn a_request_that_gets_no_answer_says_why_and_shows_no_secret<P: HttpPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let mut checks = Checks::of(peer);
    let client = checks.client(internal())?;
    checks.sent(&client, checks.get("broken"), "broken").await;
    // Nothing listens there. The secret is one a URL spells
    // percent-encoded, which no search for it would find in a message.
    let secret = Secret::new(["hunter ", "two"].concat());
    let url = SecretText::plain("http://127.0.0.1:1/").and_secret(secret);
    let answered = client.send(Request::new(Method::Get, url)).await;
    let said = came(&answered);
    let failed = ["unconnected", "broken"].contains(&said.as_str());
    let shown = format!("{answered:?}");
    let hidden = failed && !shown.contains("hunter");
    checks.check(&shown, &hidden.to_string(), "true");

    // What no client sends goes unanswered as its own kind, on every host.
    let nowhere = Request {
        addresses: Some(Vec::new()),
        ..checks.get("echo")
    };
    checks.sent(&client, nowhere, "unsendable").await;
    let broken = SecretText::plain("a\nb");
    let broken = checks.get("echo").header("X-Test", broken);
    checks.sent(&client, broken, "unsendable").await;
    checks.done()
}

#[cfg(test)]
mod tests;
