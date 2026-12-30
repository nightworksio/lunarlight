use lunarlight_crypto::Reason;

use super::*;

const ENDPOINT: &str = "https://push.example.net/push/JzLQ3raZJfFBR0aqvOMsLrt54w4rJUsV";
/// The receiver's key of RFC 8291's section 5.
const P256DH: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
/// The authentication secret of RFC 8291's section 5.
const AUTH_SECRET: &str = "BTBZMqHH6r4Tts7J_aSIgg";

fn auth(text: &str) -> Secret<String> {
    Secret::named("auth", text.to_owned())
}

#[test]
fn a_subscription_is_its_endpoint_and_its_keys() {
    let read = Subscription::from_base64url(ENDPOINT, P256DH, &auth(AUTH_SECRET)).unwrap();
    assert_eq!(read.endpoint().expose(), ENDPOINT);
    assert_eq!(read.keys().public().to_base64url(), P256DH);
    assert_eq!(read.keys().auth().name(), Some("auth"));
    let again = Subscription::new(read.endpoint().clone(), read.keys().clone());
    assert_eq!(again.endpoint(), read.endpoint());
}

#[test]
fn a_key_written_with_its_padding_is_the_same_key() {
    let padded = Subscription::from_base64url(
        ENDPOINT,
        &format!("{P256DH}="),
        &Secret::new(format!("{AUTH_SECRET}==")),
    )
    .unwrap();
    assert_eq!(padded.keys().public().to_base64url(), P256DH);
    assert_eq!(padded.keys().auth().name(), None);
    // Base64 pads with two `=` at most: a third is no padding.
    for (p256dh, secret) in [
        (format!("{P256DH}==="), AUTH_SECRET.to_owned()),
        (P256DH.to_owned(), format!("{AUTH_SECRET}===")),
    ] {
        let refused =
            Subscription::from_base64url(ENDPOINT, &p256dh, &Secret::new(secret)).unwrap_err();
        assert_eq!(refused.kind(), "keys");
    }
}

#[test]
fn the_endpoint_is_read_before_the_keys() {
    let refused = |endpoint: &str, p256dh: &str, secret: &str| {
        let error = Subscription::from_base64url(endpoint, p256dh, &auth(secret)).unwrap_err();
        (
            error.reason(),
            error
                .key()
                .map(|key| (key.reason(), key.name().map(str::to_owned))),
        )
    };
    assert_eq!(
        refused("http://push.example.net/push", "!", "!"),
        (Kind::Endpoint, None)
    );
    assert_eq!(
        refused(ENDPOINT, "BCVx", AUTH_SECRET),
        (Kind::Keys, Some((Reason::Invalid, None)))
    );
    assert_eq!(
        refused(ENDPOINT, "not base64url!", AUTH_SECRET),
        (Kind::Keys, Some((Reason::Encoding, None)))
    );
    assert_eq!(
        refused(ENDPOINT, P256DH, "BTBZMqHH6r4Tts7J_aSI"),
        (Kind::Keys, Some((Reason::Invalid, Some("auth".to_owned()))))
    );
}

#[test]
fn the_json_a_browser_writes_is_read() {
    let json = format!(
        r#"{{"endpoint":"{ENDPOINT}","expirationTime":null,"keys":{{"p256dh":"{P256DH}","auth":"{AUTH_SECRET}"}}}}"#
    );
    let read = Subscription::from_json(json.as_bytes()).unwrap();
    assert_eq!(read.endpoint().expose(), ENDPOINT);
    assert_eq!(read.keys().public().to_base64url(), P256DH);
    assert_eq!(read.keys().auth().name(), Some("auth"));
    let longest = format!("{json:<MOST_SUBSCRIPTION_BYTES$}");
    assert!(Subscription::from_json(longest.as_bytes()).is_ok());
    let longer = format!("{longest} ");
    assert_eq!(
        Subscription::from_json(longer.as_bytes())
            .unwrap_err()
            .reason(),
        Kind::Subscription
    );
}

#[test]
fn json_that_is_no_subscription_is_refused() {
    let keys = format!(r#"{{"p256dh":"{P256DH}","auth":"{AUTH_SECRET}"}}"#);
    for json in [
        "not json".to_owned(),
        "[]".to_owned(),
        format!(r#"{{"keys":{keys}}}"#),
        format!(r#"{{"endpoint":7,"keys":{keys}}}"#),
        format!(r#"{{"endpoint":"{ENDPOINT}"}}"#),
        format!(r#"{{"endpoint":"{ENDPOINT}","keys":"{P256DH}"}}"#),
        format!(r#"{{"endpoint":"{ENDPOINT}","keys":{{"auth":"{AUTH_SECRET}"}}}}"#),
        format!(r#"{{"endpoint":"{ENDPOINT}","keys":{{"p256dh":"{P256DH}"}}}}"#),
        format!(r#"{{"endpoint":"{ENDPOINT}","keys":{{"p256dh":"{P256DH}","auth":16}}}}"#),
        // Of two values under one name, at any depth and however the name
        // is escaped, another reader may keep the first.
        format!(r#"{{"endpoint":"{ENDPOINT}","endpoint":"{ENDPOINT}","keys":{keys}}}"#),
        format!(r#"{{"endpoint":"{ENDPOINT}","\u0065ndpoint":"{ENDPOINT}","keys":{keys}}}"#),
        format!(
            r#"{{"endpoint":"{ENDPOINT}","keys":{{"p256dh":"{P256DH}","auth":"{AUTH_SECRET}","auth":"{AUTH_SECRET}"}}}}"#
        ),
    ] {
        let error = Subscription::from_json(json.as_bytes()).unwrap_err();
        assert_eq!(error.reason(), Kind::Subscription, "{json}");
    }
    // Bytes that are no UTF-8 are no JSON.
    let mut unread = format!(r#"{{"endpoint":"{ENDPOINT}","keys":{keys},"x":"?"}}"#).into_bytes();
    if let Some(byte) = unread.iter_mut().rev().find(|byte| **byte == b'?') {
        *byte = 0xff;
    }
    assert_eq!(
        Subscription::from_json(&unread).unwrap_err().reason(),
        Kind::Subscription
    );
    let bad =
        format!(r#"{{"endpoint":"{ENDPOINT}","keys":{{"p256dh":"BCVx","auth":"{AUTH_SECRET}"}}}}"#);
    assert_eq!(
        Subscription::from_json(bad.as_bytes())
            .unwrap_err()
            .reason(),
        Kind::Keys
    );
}

#[test]
fn it_shows_neither_the_endpoint_s_path_nor_the_secret() {
    let read = Subscription::from_base64url(ENDPOINT, P256DH, &auth(AUTH_SECRET)).unwrap();
    let shown = format!("{read:?}");
    assert!(shown.contains("https://push.example.net"), "{shown}");
    assert!(shown.contains(P256DH), "{shown}");
    assert!(!shown.contains("JzLQ3raZ"), "{shown}");
    assert!(!shown.contains(AUTH_SECRET), "{shown}");
}

#[test]
fn a_known_subscription_is_at_a_push_service_browsers_subscribe_through() {
    let at = |endpoint: &str| Subscription::from_base64url(endpoint, P256DH, &auth(AUTH_SECRET));
    let fcm = "https://fcm.googleapis.com/fcm/send/dV8oKd1SgX8:APA91bFXy3-uXZ0_j8Jx";
    let known = at(fcm).unwrap().known().unwrap();
    assert_eq!(known.endpoint().expose(), fcm);
    for elsewhere in [ENDPOINT, "https://fcm.googleapis.com:8443/fcm/send/a"] {
        let refused = at(elsewhere).unwrap().known().unwrap_err();
        assert_eq!(refused.reason(), Kind::Service, "{elsewhere}");
    }
}
