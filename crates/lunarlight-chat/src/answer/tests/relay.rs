//! What an Apprise API and a plain webhook answer.

use lunarlight_testkit::exchange::response;

use crate::testing::secret;
use crate::{Kind, Posted, Target, Vendor};

fn apprise() -> Target {
    Target::apprise("https://a.example", secret("k")).unwrap()
}

#[test]
fn a_notice_taken_names_no_message() {
    let hook = Target::json_webhook(secret("https://h.example/x")).unwrap();
    for target in [apprise(), hook.clone()] {
        let posted = target.read(&response(200, &[], r#"{"id":"7","error":""}"#));
        assert_eq!(posted.unwrap().id(), None);
        assert!(Posted::kept(target.vendor(), "7").is_err());
    }
    let posted = hook.read(&response(204, &[], "")).unwrap();
    assert_eq!(posted.vendor(), Vendor::Webhook);
}

#[test]
fn an_apprise_refusal_says_whether_anyone_is_left_to_notify() {
    for (status, kind) in [
        (204, Kind::Gone),
        (400, Kind::Refused),
        (401, Kind::AuthFailed),
        (403, Kind::AuthFailed),
        (404, Kind::Gone),
        (413, Kind::TooLarge),
        (424, Kind::Refused),
        (429, Kind::RateLimited),
        (431, Kind::TooLarge),
        (503, Kind::Down),
    ] {
        let refused = apprise().read(&response(status, &[], "")).unwrap_err();
        assert_eq!((refused.reason(), refused.status()), (kind, Some(status)));
    }
    let said = r#"{"error":"One or more notification could not be sent"}"#;
    let refused = apprise().read(&response(424, &[], said)).unwrap_err();
    let words = refused.message().map(ToString::to_string);
    assert_eq!(
        words.as_deref(),
        Some("One or more notification could not be sent")
    );
}

#[test]
fn a_plain_webhook_s_refusal_is_its_status_alone() {
    let hook = Target::json_webhook(secret("https://h.example/x")).unwrap();
    for (status, kind) in [
        (404, Kind::Gone),
        (410, Kind::Gone),
        (431, Kind::Refused),
        (500, Kind::Down),
    ] {
        let refused = hook.read(&response(status, &[], r#"{"error":"no"}"#));
        let refused = refused.unwrap_err();
        assert_eq!((refused.reason(), refused.code()), (kind, None));
        assert_eq!(refused.message(), None);
    }
}
