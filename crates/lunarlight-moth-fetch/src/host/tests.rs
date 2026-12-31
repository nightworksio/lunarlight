use std::time::Duration;

use http::HeaderName;
use lunarlight_moth::{Feature, Limits, Stage};
use lunarlight_testkit::answered;

use super::*;

#[test]
fn an_application_is_served_within_the_limits_a_host_keeps_unless_told_otherwise() {
    let fetch = Fetch::new(App::new(()).limits(Limits::new().body(8)));
    assert_eq!(
        fetch.limits(),
        HostLimits {
            body: Some(8),
            connections: 512,
            read: Duration::from_secs(30),
            held: Duration::from_secs(300),
        }
    );
}

#[test]
fn each_limit_is_the_one_it_is_set_to() {
    let fetch = Fetch::new(App::new(()).without(Stage::BodyLimit))
        .connections(20)
        .read(Duration::from_secs(5))
        .held(Duration::from_secs(60));
    assert_eq!(
        fetch.limits(),
        HostLimits {
            body: None,
            connections: 20,
            read: Duration::from_secs(5),
            held: Duration::from_secs(60),
        }
    );
}

#[test]
fn a_started_host_keeps_its_limits_and_the_headers_it_trusts() {
    let trusted = TrustedHeaders::none().client(HeaderName::from_static("cf-connecting-ip"));
    let fetch = Fetch::new(App::new(()))
        .connections(7)
        .trusting(trusted.clone());
    let host = answered(fetch.start()).unwrap().unwrap();
    assert_eq!(host.limits().connections, 7);
    assert_eq!(host.trusted, trusted);
    assert_eq!(host.app().jobs(), []);
    let shown = format!("{host:?}");
    assert!(shown.contains("connections: 7"), "{shown}");
}

/// A part of an application no host over Fetch runs.
struct Other;

impl Feature for Other {
    fn work(&self) -> Option<&'static str> {
        Some("its tapes")
    }
}

#[test]
fn an_application_that_keeps_what_the_host_does_not_run_does_not_start() {
    let fetch = Fetch::new(App::new(()).keep(Other));
    let refused = answered(fetch.start()).unwrap().unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the application keeps what its host does not run: its tapes"
    );
}

#[test]
fn what_it_is_served_with_is_shown_and_nothing_of_the_application() {
    let shown = format!(
        "{:?}",
        Fetch::new(App::new(())).read(Duration::from_secs(2))
    );
    assert!(shown.starts_with("Fetch {"), "{shown}");
    assert!(shown.contains("read: 2s"), "{shown}");
}

#[test]
fn a_host_that_notes_panics_leaves_the_hook_of_an_application_that_keeps_its_own() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let noted = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&noted);
    let writes: Box<Noted> = Box::new(move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    let fetch = Fetch::new(App::new(()).keeping_panic_hook());
    let host = answered(fetch.started(false, Some(writes))).unwrap();
    assert!(host.is_ok());
    let caught = std::panic::catch_unwind(|| panic!("a panic the hook kept writes"));
    assert!(caught.is_err());
    assert_eq!(noted.load(Ordering::SeqCst), 0);
}
