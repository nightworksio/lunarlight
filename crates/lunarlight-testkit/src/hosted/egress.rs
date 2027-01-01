//! What a client keeps on a host that connects by itself, held to the same on
//! each such host. Each egress adapter's test component runs it there,
//! against the service `lunarlight-egress`'s `tests/hosted/service.mjs`
//! serves.
//!
//! Every such host runs a component built for wasm, and nothing serves the
//! suite where a test runs natively, so it is built for wasm, and for this
//! crate's own tests, which hold what the suite asks to a host that answers
//! nothing as the service would.

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use lunarlight_egress::{Outward, Policy, Timeout, Unkept};
use lunarlight_http::{
    Credential, Http, HttpError, Method, Request, Response, StreamedHttp, UnansweredKind,
};
use lunarlight_secret::{Secret, SecretText};

use super::{CONFORMS, said};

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

/// Runs the suite of every host that connects by itself with `client`,
/// which makes the adapter's client under a policy, against the service at
/// `service`, on a host that reads a header's byte past ASCII as `reads`
/// says, and answers what failed, a line for each, or
/// [`CONFORMS`](super::CONFORMS).
pub async fn egress_conformance<H: Http>(
    client: impl Fn(Policy) -> Result<H, Unkept>,
    service: &str,
    reads: HeaderBytes,
) -> String {
    let mut suite = Suite {
        client,
        service,
        reads,
        failures: Vec::new(),
    };
    match suite.run().await {
        Err(unkept) => unkept.to_string(),
        Ok(()) => said(suite.failures.into_iter().map(Err::<(), String>)),
    }
}

/// Runs [`egress_conformance`] with a `client` whose every body is read as
/// it arrives, so that each rule of a whole body is held to it as well, and
/// then asks that a body is handed over before it has ended, is refused at
/// the piece that passes the most that is read, and is given up on where its
/// service stops halfway.
pub async fn streamed_conformance<H: StreamedHttp>(
    client: impl Fn(Policy) -> Result<H, Unkept>,
    service: &str,
    reads: HeaderBytes,
) -> String {
    let gathered = |policy: Policy| client(policy).map(Gathered);
    let suite = egress_conformance(gathered, service, reads).await;
    let mut failures: Vec<String> = (suite != CONFORMS).then_some(suite).into_iter().collect();
    failures.extend(arriving(&client, service).await);
    said(failures.into_iter().map(Err::<(), String>))
}

/// A client whose answers are streamed, as one that answers with a whole
/// body: it reads each to its end.
struct Gathered<H>(H);

impl<H: StreamedHttp> Http for Gathered<H> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.0.stream(request).await?.whole().await
    }
}

/// What a whole body does not show of `client`'s streamed ones, a line for
/// each that is wrong.
async fn arriving<H: StreamedHttp>(
    client: &impl Fn(Policy) -> Result<H, Unkept>,
    service: &str,
) -> Vec<String> {
    let policy = Policy::STANDARD
        .outward(Outward::InternalAllowed)
        .idle(BRIEF);
    let client = match client(policy) {
        Ok(client) => client,
        Err(unkept) => return vec![unkept.to_string()],
    };
    let get =
        |path: &str| Request::new(Method::Get, SecretText::plain(format!("{service}/{path}")));
    let mut wrong = Vec::new();
    // Forty bytes, a fortieth of a second apart: the first is there long
    // before the last is sent.
    let first = first_and_end(&client, get("trickling")).await;
    if !(1..40).contains(&first.0) || first.1 != "40 ended" {
        wrong.push(format!("a body handed over as it arrives: {first:?}"));
    }
    let long = first_and_end(&client, get("trickling").at_most(3)).await;
    // Whatever pieces the host makes of them, no more than three are handed
    // over.
    if !["0 too_long", "1 too_long", "2 too_long", "3 too_long"].contains(&long.1.as_str()) {
        wrong.push(format!("a body past the most that is read: {long:?}"));
    }
    let timed_out = UnansweredKind::TimedOut.name();
    let stalled = first_and_end(&client, get("stalled")).await;
    if stalled != (1, format!("1 {timed_out}")) {
        wrong.push(format!("a body that stops halfway: {stalled:?}"));
    }
    wrong
}

/// How many bytes `request`'s body had handed over at its first piece, and
/// how many in all with how it ended.
async fn first_and_end(client: &impl StreamedHttp, request: Request) -> (usize, String) {
    let mut streamed = match client.stream(request).await {
        Ok(streamed) => streamed,
        Err(error) => return (0, error.kind().to_owned()),
    };
    let mut first = None;
    let end = loop {
        match streamed.piece().await {
            Ok(Some(piece)) => first = first.or(Some(piece.len())),
            Ok(None) => break "ended",
            Err(error) => break error.kind(),
        }
    };
    (first.unwrap_or(0), format!("{} {end}", streamed.read()))
}

struct Suite<'s, C> {
    client: C,
    service: &'s str,
    reads: HeaderBytes,
    failures: Vec<String>,
}

/// What came of a request, in one line.
fn came(answered: &Result<Response, HttpError>) -> String {
    match answered {
        Ok(response) => {
            let body = response.body.as_deref().map(String::from_utf8_lossy);
            let body = body.as_deref().unwrap_or("[too long]");
            format!("{} {body}", response.status)
        }
        Err(error) => error.unanswered().name().to_owned(),
    }
}

impl<H: Http, C: Fn(Policy) -> Result<H, Unkept>> Suite<'_, C> {
    fn get(&self, path: &str) -> Request {
        let url = format!("{}/{path}", self.service);
        Request::new(Method::Get, SecretText::plain(url))
    }

    fn check(&mut self, what: &str, found: &str, expected: &str) {
        if found != expected {
            self.failures
                .push(format!("{what}: {found:.200}, not {expected:.200}"));
        }
    }

    /// The policy that waits `total` for a request and reads as much as
    /// any policy may.
    fn within(total: Timeout) -> Policy {
        Policy {
            total: Some(total),
            body_most: Policy::MOST_BODY_BYTES,
            ..Policy::STANDARD.outward(Outward::InternalAllowed)
        }
    }

    /// Checks what comes of `request`, sent with `client`.
    async fn sent(&mut self, client: &H, request: Request, expected: &str) {
        let what = request.to_string();
        let answered = client.send(request).await;
        self.check(&what, &came(&answered), expected);
    }

    async fn run(&mut self) -> Result<(), Unkept> {
        let refused = (self.client)(Policy::STANDARD).err();
        let names = refused == Some(Unkept::Names);
        self.check("the standard policy", &names.to_string(), "true");
        let looked_up = Policy::STANDARD
            .outward(Outward::NamesUnchecked)
            .special_use_looked_up();
        let refused = (self.client)(looked_up).err() == Some(Unkept::SpecialUse);
        self.check("special-use names looked up", &refused.to_string(), "true");
        let internal = (self.client)(Policy::STANDARD.outward(Outward::InternalAllowed))?;
        self.exchanged(&internal).await;
        self.redirected(&internal).await?;
        self.bounded(&internal).await?;
        self.by_deadline().await?;
        self.unanswered(&internal).await;
        let outward = (self.client)(Policy::STANDARD.outward(Outward::NamesUnchecked))?;
        self.sent(&outward, self.get("echo"), "refused").await;
        Ok(())
    }

    async fn exchanged(&mut self, client: &H) {
        // A token no header could carry is sent with none, which the
        // service's echo shows.
        let token = Credential::new(Secret::named("TOKEN", ["hunter", "2"].concat())).ok();
        for method in [Method::Post, Method::Put, Method::Patch, Method::Delete] {
            let request = Request {
                method,
                ..self.get("echo?a=b%20c#part")
            };
            let request = token.iter().fold(request, Request::bearer);
            let answered = client.send(request.body("{}")).await;
            let said = format!("201 {method} /echo?a=b%20c Bearer hunter2 2 {{}}");
            self.check("a request as given", &came(&answered), &said);
            let headers = answered
                .map(|response| response.headers)
                .unwrap_or_default();
            let header = |name| {
                let value = headers.get(name).map(|value| value.expose().to_string());
                value.unwrap_or_default()
            };
            self.check("a header", &header("x-test"), "yes");
            // The service writes a byte past ASCII, which is read as the
            // host reads it.
            let cafe = self.reads.cafe();
            self.check("a header past ASCII", &header("x-note"), cafe);
        }
        let large = "a".repeat(MEBIBYTE);
        let request = Request {
            method: Method::Post,
            ..self.get("echo")
        };
        let said = format!("201 POST /echo undefined 1048576 {large}");
        self.sent(client, request.body(large), &said).await;
        self.sent(client, self.get("empty"), "204 ").await;
    }

    async fn redirected(&mut self, client: &H) -> Result<(), Unkept> {
        let request = self.get("moved");
        self.sent(client, request.clone(), "302 over there").await;
        let following = (self.client)(Policy {
            redirects: 1,
            ..Policy::STANDARD.outward(Outward::InternalAllowed)
        })?;
        let said = "201 GET /echo undefined 0 ";
        self.sent(&following, request, said).await;
        Ok(())
    }

    async fn bounded(&mut self, client: &H) -> Result<(), Unkept> {
        for path in ["said", "unsaid"] {
            let request = self.get(path);
            let whole = request.clone().at_most(12);
            self.sent(client, whole, "200 abcdefghijkl").await;
            self.sent(client, request.at_most(11), "200 [too long]")
                .await;
        }
        // A body announced as longer than is read is not read, so one that
        // breaks off before its end is too long, and no failure.
        let cut = self.get("cut").at_most(11);
        self.sent(client, cut, "200 [too long]").await;
        // A `HEAD` is answered with the length a `GET`'s body would have,
        // and no body, which is not too long however little is read.
        let head = Request {
            method: Method::Head,
            ..self.get("said")
        };
        self.sent(client, head.at_most(1), "200 ").await;
        // How often one was given up before, as the service may have been
        // asked by another suite.
        let left = client.send(self.get("left")).await;
        let left: u32 = came(&left)
            .strip_prefix("200 ")
            .and_then(|count| count.parse().ok())
            .unwrap_or_default();
        let endless = self.get("endless");
        let much = endless.at_most(MEBIBYTE);
        self.sent(client, much, "200 [too long]").await;

        let brief = (self.client)(Self::within(BRIEF))?;
        for path in ["silent", "dripping", "stalled"] {
            self.sent(&brief, self.get(path), "timed_out").await;
        }
        // Asked after the time the others took, so that the service has
        // noticed that the endless body was given up.
        let once_more = format!("200 {}", left.saturating_add(1));
        self.sent(client, self.get("left"), &once_more).await;
        // It always has more to read, and is given up all the same. It comes
        // at a pace that cannot reach the ceiling within the time, so that
        // what ends it is the time, on a host of any speed.
        let brief = (self.client)(Self::within(BRIEFER))?;
        let torrent = self.get("torrent").at_most(Policy::MOST_BODY_BYTES);
        self.sent(&brief, torrent, "timed_out").await;
        // A waiting call has no total, and what never answers and what
        // stops between two parts are given up on at its idle all the same.
        let waiting = Self::within(BRIEF).idle(BRIEF).without_total();
        let waiting = (self.client)(waiting)?;
        for path in ["silent", "stalled"] {
            self.sent(&waiting, self.get(path), "timed_out").await;
        }
        // What keeps coming a part at a time is waited for past the idle,
        // as each part sets it again.
        let trickled = format!("200 {}", "a".repeat(40));
        self.sent(&waiting, self.get("trickling"), &trickled).await;
        Ok(())
    }

    /// A deadline is over the whole, however the answer keeps coming: one that
    /// ends by itself, and would be read to its end where the policy's
    /// deadline were passed over, is given up on. A host that cannot give one
    /// up says so by its kind.
    async fn by_deadline(&mut self) -> Result<(), Unkept> {
        let policy = Policy::STANDARD
            .outward(Outward::InternalAllowed)
            .deadline(BRIEF);
        match (self.client)(policy) {
            Err(Unkept::Deadline) => Ok(()),
            Err(unkept) => Err(unkept),
            Ok(client) => {
                let trickling = self.get("trickling");
                self.sent(&client, trickling, "timed_out").await;
                Ok(())
            }
        }
    }

    async fn unanswered(&mut self, client: &H) {
        self.sent(client, self.get("broken"), "broken").await;
        // Nothing listens there. The secret is one a URL spells
        // percent-encoded, which no search for it would find in a message.
        let secret = Secret::new(["hunter ", "two"].concat());
        let url = SecretText::plain("http://127.0.0.1:1/").and_secret(secret);
        let answered = client.send(Request::new(Method::Get, url)).await;
        let said = came(&answered);
        let failed = ["unconnected", "broken"].contains(&said.as_str());
        let shown = format!("{answered:?}");
        let hidden = failed && !shown.contains("hunter");
        self.check(&shown, &hidden.to_string(), "true");

        let held = Request {
            addresses: Some(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]),
            ..self.get("echo")
        };
        self.sent(client, held, "refused").await;
        // What no client sends goes unanswered as its own kind, on every host.
        let nowhere = Request {
            addresses: Some(Vec::new()),
            ..self.get("echo")
        };
        self.sent(client, nowhere, "unsendable").await;
        let broken = SecretText::plain("a\nb");
        let broken = self.get("echo").header("X-Test", broken);
        self.sent(client, broken, "unsendable").await;
    }
}

#[cfg(test)]
mod tests;
