use super::*;

const FCM: &str = "https://fcm.googleapis.com/fcm/send/dV8oKd1SgX8:APA91bFXy3-uXZ0_j8Jx";
const MOZILLA: &str = "https://updates.push.services.mozilla.com/wpush/v2/gAAAAABl_1H4nZB2";
const APPLE: &str = "https://web.push.apple.com/QGuQyavXutnMH8b8EXA8m2RNN0FbXcKMcy7bUmoWJ_Ma";
const WINDOWS: &str = "https://wns2-par02p.notify.windows.com/w/?token=BQYAAAB%2bD7k2qs";

#[test]
fn every_push_service_s_endpoint_is_taken_as_it_was_given() {
    for text in [FCM, MOZILLA, APPLE, WINDOWS] {
        assert_eq!(Endpoint::new(text).unwrap().expose(), text);
    }
}

#[test]
fn its_origin_and_host_are_written_one_way() {
    let endpoint = Endpoint::new("https://Push.Example.NET:443/push/abc").unwrap();
    assert_eq!(endpoint.origin(), "https://push.example.net");
    assert_eq!(endpoint.host(), "push.example.net");
    let ported = Endpoint::new("https://push.example.net:8443/push/abc").unwrap();
    assert_eq!(ported.origin(), "https://push.example.net:8443");
    assert_eq!(ported.host(), "push.example.net");
    let literal = Endpoint::new("https://[::1]:8443/push").unwrap();
    assert_eq!(literal.origin(), "https://[::1]:8443");
    assert_eq!(literal.host(), "[::1]");
    assert_eq!(
        Endpoint::new(WINDOWS).unwrap().host(),
        "wns2-par02p.notify.windows.com"
    );
}

#[test]
fn an_endpoint_is_an_https_url_with_a_host_and_no_login_or_fragment() {
    let longest = format!(
        "https://push.example.net/{}",
        "a".repeat(MOST_ENDPOINT_BYTES - 25)
    );
    assert_eq!(longest.len(), MOST_ENDPOINT_BYTES);
    assert!(Endpoint::new(&longest).is_ok());
    for text in [
        String::new(),
        "push.example.net/push".to_owned(),
        "http://push.example.net/push".to_owned(),
        "https:///push".to_owned(),
        "https://user:pass@push.example.net/push".to_owned(),
        "https://push.example.net/push#here".to_owned(),
        "https://push.example.net/pu sh".to_owned(),
        "https://push.example.net/p\u{fc}sh".to_owned(),
        "ftp://push.example.net/push".to_owned(),
        format!("{longest}a"),
    ] {
        let error = Endpoint::new(&text).unwrap_err();
        assert_eq!(error.reason(), Kind::Endpoint, "{text}");
    }
}

#[test]
fn it_shows_its_origin_and_not_the_path_that_names_the_browser() {
    let endpoint = Endpoint::new(MOZILLA).unwrap();
    let shown = format!("{endpoint:?}");
    assert_eq!(
        shown,
        r#"Endpoint { origin: "https://updates.push.services.mozilla.com", path: [REDACTED] }"#
    );
    let url = endpoint.url();
    assert_eq!(
        url.redacted(),
        "https://updates.push.services.mozilla.com[REDACTED:a push endpoint's path]"
    );
    assert_eq!(url.expose().as_str(), MOZILLA);
}

#[test]
fn an_endpoint_says_which_push_service_it_is_at() {
    for (text, service) in [
        (FCM, Some(PushService::Fcm)),
        (MOZILLA, Some(PushService::Mozilla)),
        (APPLE, Some(PushService::Apple)),
        (WINDOWS, Some(PushService::Windows)),
        (
            "https://FCM.googleapis.com:443/fcm/send/a",
            Some(PushService::Fcm),
        ),
        // A port of its own is no service's.
        ("https://fcm.googleapis.com:8443/fcm/send/a", None),
        ("https://push.example.net/push/abc", None),
        ("https://[::1]:8443/push", None),
    ] {
        assert_eq!(Endpoint::new(text).unwrap().service(), service, "{text}");
    }
}
