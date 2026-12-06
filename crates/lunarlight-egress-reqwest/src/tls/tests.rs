use std::net::{IpAddr, Ipv4Addr};

use lunarlight_http::{Http as _, HttpError, Request, Response, UnansweredKind};
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::version::{TLS12, TLS13};

use super::*;
use crate::http::ReqwestHttp;
use crate::testing::{Made, certificate, get, serve_tls};

/// `der` in PEM.
fn pem(der: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = "-----BEGIN CERTIFICATE-----\n".to_owned();
    for group in der.chunks(3) {
        let byte = |at: usize| u32::from(group.get(at).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for (at, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            let digit = DIGITS[(bits >> shift & 63) as usize];
            text.push(if at > group.len() {
                '='
            } else {
                char::from(digit)
            });
        }
    }
    text + "\n-----END CERTIFICATE-----\n"
}

fn pinning(pins: &[Pin]) -> Policy {
    Policy {
        pins: Some(pins.to_vec()),
        ..Policy::STANDARD
    }
}

fn trusting(pem: String) -> Policy {
    let roots = Roots {
        origin: "ca.pem".to_owned(),
        pem,
    };
    Policy {
        roots: Some(roots),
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
    answered.is_err_and(|error| error.unanswered() == UnansweredKind::Unconnected)
}

#[test]
fn a_pin_is_the_sha256_of_the_whole_certificate() {
    assert_eq!(
        pin(b"abc").to_string(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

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
        assert!(refused(pinning(&[]), port).await, "no pin accepts nothing");
        assert!(
            refused(Policy::STANDARD, port).await,
            "no authority signed it"
        );
    }
}

/// A certificate is public. Whoever presents a pinned one without its key is
/// not who it names.
#[tokio::test]
async fn a_pinned_certificate_shown_without_its_key_is_refused() {
    let (made, thief): (Made, Made) = (certificate(), certificate());
    for version in [&TLS12, &TLS13] {
        let port = serve_tls(&made, &thief, version).await;
        assert!(refused(pinning(&[pin(&made.der)]), port).await);
    }
}

/// A pin trusts no root, the ones the policy adds among them.
#[tokio::test]
async fn a_policy_s_roots_are_trusted_and_not_beside_a_pin() {
    let made = certificate();
    let port = serve_tls(&made, &made, &TLS13).await;
    let policy = trusting(pem(&made.der));
    assert!(asked(policy.clone(), "https", port).await.is_ok());
    let pinned = Policy {
        pins: Some(vec![Pin::new([0; 32])]),
        ..policy
    };
    assert!(refused(pinned, port).await);
}

#[tokio::test]
async fn a_pinned_client_sends_nothing_in_the_clear() {
    let made = certificate();
    let port = serve_tls(&made, &made, &TLS13).await;
    let unsent = asked(pinning(&[pin(&made.der)]), "http", port).await;
    assert_eq!(unsent.unwrap_err().unanswered(), UnansweredKind::Refused);
}

#[test]
fn roots_are_trusted_beside_the_public_ones_or_said_to_be_unreadable() {
    let count = |policy: &Policy| trusted(policy.roots.as_ref()).map(|roots| roots.len());
    let public = count(&Policy::STANDARD).unwrap();
    assert_eq!(count(&trusting(pem(&certificate().der))), Ok(public + 1));
    let wrapped =
        |body| format!("-----BEGIN CERTIFICATE-----\n{body}\n-----END CERTIFICATE-----\n");
    for unreadable in [wrapped("AAAA"), wrapped("!!!!"), String::new()] {
        let error = accepting(&trusting(unreadable.clone()), default_provider()).err();
        assert!(
            matches!(&error, Some(BuildError::Roots { origin, .. }) if origin == "ca.pem"),
            "{unreadable:?}: {error:?}"
        );
    }
}

#[test]
fn tls_without_a_cipher_suite_is_not_set_up() {
    let provider = CryptoProvider {
        cipher_suites: Vec::new(),
        ..default_provider()
    };
    let error = accepting(&Policy::STANDARD, provider).err();
    assert!(
        matches!(error, Some(BuildError::Client { .. })),
        "{error:?}"
    );
}
