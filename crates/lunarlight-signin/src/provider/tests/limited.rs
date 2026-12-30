use std::time::Duration;

use lunarlight_store::Rate;

use super::*;
use crate::testing::keys;

/// The clients a test begins sign-ins for: two addresses of their own.
const CLIENTS: [&str; 2] = ["192.0.2.1", "198.51.100.7"];

/// A sign-in at `provider` begun for `client`, in `ports`.
fn begun_for(
    ports: &Ports,
    provider: &Provider,
    client: Option<&str>,
) -> Result<Redirect, SignInRefusal> {
    run(provider.begin(&ports.kv, &ports.random, &ports.clock, client))
}

/// How many sign-ins `ports` keeps.
fn kept(ports: &Ports) -> usize {
    keys(ports, &["auth", "sign-in"]).len()
}

#[test]
fn a_client_is_let_twenty_sign_ins_at_once_and_one_more_every_six_seconds() {
    let ports = Ports::seeded(1);
    let provider = provider();
    for number in 0..20 {
        assert!(
            begun_for(&ports, &provider, Some(CLIENTS[0])).is_ok(),
            "{number}"
        );
    }
    assert_eq!(
        begun_for(&ports, &provider, Some(CLIENTS[0])).unwrap_err(),
        SignInRefusal::Throttled {
            wait: Some(Duration::from_secs(6))
        }
    );
    // One past its limit keeps nothing.
    assert_eq!(kept(&ports), 20);
    // Another client is counted apart, and so is a request of no client.
    assert!(begun_for(&ports, &provider, Some(CLIENTS[1])).is_ok());
    assert!(begun_for(&ports, &provider, None).is_ok());
    ports.later(6);
    assert!(begun_for(&ports, &provider, Some(CLIENTS[0])).is_ok());
    // The limit's key holds no address of a client's.
    let limits = keys(&ports, &["auth", "limit"]);
    assert_eq!(limits.len(), 2);
    for key in limits.iter().flatten() {
        assert!(CLIENTS.iter().all(|client| !key.contains(client)), "{key}");
    }
}

#[test]
fn the_application_names_another_rate_and_another_place() {
    let ports = Ports::seeded(1);
    let one = provider()
        .clients(Rate::every(Duration::from_secs(30)).burst(1))
        .prefix("notes");
    assert!(begun_for(&ports, &one, Some(CLIENTS[0])).is_ok());
    assert_eq!(
        begun_for(&ports, &one, Some(CLIENTS[0])).unwrap_err(),
        SignInRefusal::Throttled {
            wait: Some(Duration::from_secs(30))
        }
    );
    assert_eq!(keys(&ports, &["notes", "limit"]).len(), 1);
    assert_eq!(keys(&ports, &["auth", "limit"]).len(), 0);
}

#[test]
fn a_device_s_sign_in_is_counted_against_the_same_limit() {
    let ports = Ports::seeded(1);
    let provider = provider()
        .device(DEVICE)
        .clients(Rate::every(Duration::from_secs(30)).burst(1));
    assert!(begun_for(&ports, &provider, Some(CLIENTS[0])).is_ok());
    // The provider is asked for no codes for a client past its limit.
    let http = ScriptedHttp::default();
    let refused = provider.begin_device(
        &ports.kv,
        &http,
        &ports.random,
        &ports.clock,
        Some(CLIENTS[0]),
    );
    assert_eq!(
        run(refused).unwrap_err(),
        SignInRefusal::Throttled {
            wait: Some(Duration::from_secs(30))
        }
    );
    assert_eq!(http.sent(), []);
    http.finish().unwrap();
}

#[test]
fn a_store_that_cannot_count_lets_no_sign_in_begin() {
    let ports = Ports::seeded(1);
    let failing = crate::testing::Failing::after(&ports.kv, "limit", 0);
    let provider = provider();
    let refused = provider.begin(&failing, &ports.random, &ports.clock, Some(CLIENTS[0]));
    assert!(matches!(run(refused), Err(SignInRefusal::Store { .. })));
    assert_eq!(kept(&ports), 0);
}
