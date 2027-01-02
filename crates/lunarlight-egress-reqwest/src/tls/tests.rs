use std::net::{IpAddr, Ipv4Addr};

use lunarlight_egress::{Identity, Roots};
use lunarlight_http::{Http as _, HttpError, Request, Response, UnansweredKind, UnconnectedKind};
use lunarlight_secret::Secret;
use rustls::version::{TLS12, TLS13};

use super::*;
use crate::http::ReqwestHttp;
use crate::testing::{certificate, get, serve_tls};

fn pinning(pins: &[Pin]) -> Policy {
    Policy {
        pins: Some(pins.to_vec()),
        ..Policy::STANDARD
    }
}

/// What a client of `policy` is answered by `service.example` on `port` of
/// this machine, over `scheme`.
async fn asked(policy: Policy, scheme: &str, port: u16) -> Result<Response, HttpError> {
    let request = Request {
        addresses: Some(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]),
        ..get(&format!("{scheme}://service.example:{port}/"))
    };
    ReqwestHttp::new(policy).unwrap().send(request).await
}

async fn refused(policy: Policy, port: u16) -> bool {
    let answered = asked(policy, "https", port).await;
    answered.is_err_and(|error| error.unconnected() == Some(UnconnectedKind::Untrusted))
}

#[test]
fn a_pin_is_the_sha256_of_the_whole_certificate() {
    assert_eq!(
        pin(b"abc").to_string(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

/// What is accepted is `lunarlight-native`'s to say, and its tests say it;
/// this is that the client is made with what the policy pins.
#[tokio::test]
async fn a_pinned_certificate_is_accepted_and_any_other_is_refused() {
    let made = certificate();
    let pinned = pin(&made.der);
    let other = Pin::new([0; 32]);
    for version in [&TLS12, &TLS13] {
        let port = serve_tls(&made, &made, version).await;
        let answered = asked(pinning(&[other, pinned]), "https", port).await;
        assert_eq!(answered.unwrap().body.as_deref(), Some(&b"over tls"[..]));
        assert!(refused(pinning(&[other]), port).await);
        assert!(
            refused(Policy::STANDARD, port).await,
            "no authority signed it"
        );
    }
}

#[tokio::test]
async fn a_pinned_client_sends_nothing_in_the_clear() {
    let made = certificate();
    let port = serve_tls(&made, &made, &TLS13).await;
    let unsent = asked(pinning(&[pin(&made.der)]), "http", port).await;
    assert_eq!(unsent.unwrap_err().unanswered(), UnansweredKind::Refused);
}

#[test]
fn roots_or_an_identity_that_cannot_be_read_build_no_client() {
    let roots = Roots {
        origin: "ca.pem".to_owned(),
        pem: String::new(),
    };
    let unread = Policy {
        roots: Some(roots),
        ..Policy::STANDARD
    };
    assert_eq!(
        ReqwestHttp::new(unread).err(),
        Some(BuildError::Roots {
            origin: "ca.pem".to_owned(),
            reason: "there is no certificate in them".to_owned(),
        })
    );
    let chainless = Policy {
        identity: Some(Identity::new("", Secret::new(String::new()))),
        ..Policy::STANDARD
    };
    assert_eq!(
        ReqwestHttp::new(chainless).err(),
        Some(BuildError::Identity {
            reason: "there is no certificate in its chain".to_owned(),
        })
    );
}
