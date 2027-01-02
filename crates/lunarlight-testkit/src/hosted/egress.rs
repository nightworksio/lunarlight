//! What a client keeps on a host that connects by itself, held to the same on
//! each such host. Each egress adapter's test component runs it there,
//! against the service `lunarlight-egress`'s `tests/hosted/service.mjs`
//! serves.
//!
//! What every client does is [`http_conformance`], which runs here as it does
//! where a test runs natively. What is asked beside it is what such a host
//! cannot keep and its adapter refuses: it cannot tell where a name leads, nor
//! hold a request to an address.
//!
//! Every such host runs a component built for wasm, so this is built for wasm,
//! and for this crate's own tests, which hold what the suite asks to a host
//! that answers nothing as the service would.

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use lunarlight_egress::{HostedError, Outward, Policy, Timeout};
use lunarlight_http::{Http, HttpError, Method, Request, Response, StreamedHttp, UnansweredKind};
use lunarlight_secret::SecretText;

use super::{CONFORMS, said};
pub use crate::conformance::HeaderBytes;
use crate::conformance::{HttpPeer, came, http_conformance};

/// How long a body is waited for that never ends.
const BRIEF: Timeout = match Timeout::new(Duration::from_millis(400)) {
    Ok(brief) => brief,
    Err(_) => Timeout::seconds::<1>(),
};

/// The client of an adapter for a host that connects by itself, as
/// [`http_conformance`] takes one.
struct Hosted<'s, C> {
    client: C,
    service: &'s str,
    reads: HeaderBytes,
}

impl<H: Http, C: Fn(Policy) -> Result<H, HostedError>> HttpPeer for Hosted<'_, C> {
    type Client = H;
    type Unmade = HostedError;

    fn client(&self, policy: Policy) -> Result<Option<H>, HostedError> {
        match (self.client)(policy) {
            Err(HostedError::Deadline) => Ok(None),
            made => made.map(Some),
        }
    }

    fn service(&self) -> &str {
        self.service
    }

    fn reads(&self) -> HeaderBytes {
        self.reads
    }
}

/// Runs the suite of every host that connects by itself with `client`,
/// which makes the adapter's client under a policy, against the service at
/// `service`, on a host that reads a header's byte past ASCII as `reads`
/// says, and answers what failed, a line for each, or
/// [`CONFORMS`](super::CONFORMS).
pub async fn egress_conformance<H: Http>(
    client: impl Fn(Policy) -> Result<H, HostedError>,
    service: &str,
    reads: HeaderBytes,
) -> String {
    let hosted = Hosted {
        client,
        service,
        reads,
    };
    let looked_up = Policy::STANDARD
        .outward(Outward::NamesUnchecked)
        .special_use_looked_up();
    let mut wrong: Vec<String> = [
        ("the standard policy", Policy::STANDARD, HostedError::Names),
        (
            "special-use names looked up",
            looked_up,
            HostedError::SpecialUse,
        ),
    ]
    .into_iter()
    .filter(|(_, policy, unkept)| (hosted.client)(policy.clone()).err() != Some(*unkept))
    .map(|(what, _, unkept)| format!("{what}: not refused as {}", unkept.kind()))
    .collect();
    let ran = http_conformance().run(&hosted).await;
    wrong.extend(ran.err().map(|failures| failures.to_string()));
    let echo = Request::new(Method::Get, SecretText::plain(format!("{service}/echo")));
    let held = Request {
        addresses: Some(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]),
        ..echo.clone()
    };
    for (what, outward, request) in [
        (
            "a request to an internal address",
            Outward::NamesUnchecked,
            echo,
        ),
        (
            "a request held to an address",
            Outward::InternalAllowed,
            held,
        ),
    ] {
        let came = match (hosted.client)(Policy::STANDARD.outward(outward)) {
            Ok(client) => came(&client.send(request).await),
            Err(unkept) => unkept.to_string(),
        };
        if came != "refused" {
            wrong.push(format!("{what}: {came:.200}, not refused"));
        }
    }
    said(wrong.into_iter().map(Err::<(), String>))
}

/// Runs [`egress_conformance`] with a `client` whose every body is read as
/// it arrives, so that each rule of a whole body is held to it as well, and
/// then asks that a body is handed over before it has ended, is refused at
/// the piece that passes the most that is read, and is given up on where its
/// service stops halfway.
pub async fn streamed_conformance<H: StreamedHttp>(
    client: impl Fn(Policy) -> Result<H, HostedError>,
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
    client: &impl Fn(Policy) -> Result<H, HostedError>,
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

#[cfg(test)]
mod tests;
