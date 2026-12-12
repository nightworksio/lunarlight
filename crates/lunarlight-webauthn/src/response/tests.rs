use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::json;

use super::*;

/// A registration's JSON, `more` merged into its top level and `inner`
/// into its `response`.
fn registration(more: &Value, inner: &Value) -> Vec<u8> {
    written(
        json!({
            "id": "AQID",
            "rawId": "AQID",
            "type": "public-key",
            "authenticatorAttachment": "platform",
            "clientExtensionResults": {},
            "response": {
                "clientDataJSON": URL_SAFE_NO_PAD.encode(b"{}"),
                "attestationObject": URL_SAFE_NO_PAD.encode([0xa0]),
                "transports": ["internal", "hybrid"],
            },
        }),
        more,
        inner,
    )
}

/// An authentication's JSON, `more` merged into its top level and `inner`
/// into its `response`.
fn authentication(more: &Value, inner: &Value) -> Vec<u8> {
    written(
        json!({
            "id": "AQID",
            "rawId": "AQID",
            "type": "public-key",
            "response": {
                "clientDataJSON": URL_SAFE_NO_PAD.encode(b"{}"),
                "authenticatorData": URL_SAFE_NO_PAD.encode([1; 37]),
                "signature": URL_SAFE_NO_PAD.encode([2; 70]),
                "userHandle": "dXNlcg",
            },
        }),
        more,
        inner,
    )
}

/// `value` with `more` merged in and `inner` into its `response`, a member
/// that is `null` taken out.
fn written(mut value: Value, more: &Value, inner: &Value) -> Vec<u8> {
    let merge = |into: &mut Value, from: &Value| {
        for (name, member) in from.as_object().unwrap() {
            let object = into.as_object_mut().unwrap();
            if member.is_null() {
                object.remove(name);
            } else {
                object.insert(name.clone(), member.clone());
            }
        }
    };
    merge(&mut value["response"], inner);
    merge(&mut value, more);
    value.to_string().into_bytes()
}

#[test]
fn a_registration_is_read_with_what_the_browser_said_of_its_passkey() {
    let read = RegistrationResponse::from_json(&registration(&json!({}), &json!({}))).unwrap();
    assert_eq!(read.id(), [1, 2, 3]);
    assert_eq!(read.client_data, b"{}");
    assert_eq!(read.attestation_object, [0xa0]);
    assert_eq!(read.transports, ["internal", "hybrid"]);
    assert_eq!(read.discoverable, None);
    let more = json!({ "clientExtensionResults": { "credProps": { "rk": true } } });
    let found =
        RegistrationResponse::from_json(&registration(&more, &json!({ "transports": null })))
            .unwrap();
    assert_eq!(
        (found.discoverable, found.transports.len()),
        (Some(true), 0)
    );
    let unknown = json!({ "clientExtensionResults": { "credProps": {} } });
    assert_eq!(
        RegistrationResponse::from_json(&registration(&unknown, &json!({})))
            .unwrap()
            .discoverable,
        None
    );
    // Transports not named as one is are passed over, with a second of one
    // and those past the most.
    let listed =
        json!({ "transports": ["usb", "USB", "usb", "a", "b", "c", "d", "e", "f", "g", "h"] });
    let kept = RegistrationResponse::from_json(&registration(&json!({}), &listed)).unwrap();
    assert_eq!(kept.transports, ["usb", "a", "b", "c", "d", "e", "f", "g"]);
    assert_eq!(RegistrationResponse::new(&[1], b"{}", &[0xa0]).id(), [1]);
}

#[test]
fn a_registration_that_is_not_a_response_is_refused() {
    let cases = [
        (json!({ "type": "password" }), json!({})),
        (json!({ "type": null }), json!({})),
        (json!({ "rawId": "AQIE" }), json!({})),
        (json!({ "rawId": null }), json!({})),
        (json!({ "id": "AQID=", "rawId": "AQID=" }), json!({})),
        (json!({ "id": "", "rawId": "" }), json!({})),
        (json!({ "response": [] }), json!({})),
        (json!({ "clientExtensionResults": [] }), json!({})),
        (
            json!({ "clientExtensionResults": { "credProps": true } }),
            json!({}),
        ),
        (
            json!({ "clientExtensionResults": { "credProps": { "rk": "yes" } } }),
            json!({}),
        ),
        (json!({}), json!({ "clientDataJSON": null })),
        (json!({}), json!({ "attestationObject": "+" })),
        (json!({}), json!({ "transports": "usb" })),
        (json!({}), json!({ "transports": [1] })),
    ];
    for (more, inner) in cases {
        let json = registration(&more, &inner);
        assert_eq!(
            RegistrationResponse::from_json(&json).unwrap_err().kind(),
            "response",
            "{more} {inner}"
        );
    }
    for json in [&b"[]"[..], b"{", &vec![b' '; MOST_RESPONSE_BYTES + 1]] {
        assert_eq!(
            RegistrationResponse::from_json(json).unwrap_err().kind(),
            "response"
        );
        assert_eq!(
            AuthenticationResponse::from_json(json).unwrap_err().kind(),
            "response"
        );
    }
    // A response of the most bytes is read, and one a byte longer is not.
    let mut longest = registration(&json!({}), &json!({}));
    longest.resize(MOST_RESPONSE_BYTES, b' ');
    assert!(RegistrationResponse::from_json(&longest).is_ok());
    longest.push(b' ');
    assert_eq!(
        RegistrationResponse::from_json(&longest)
            .unwrap_err()
            .kind(),
        "response"
    );
}

#[test]
fn an_authentication_is_read_with_its_user_handle_where_it_has_one() {
    let read = AuthenticationResponse::from_json(&authentication(&json!({}), &json!({}))).unwrap();
    assert_eq!(
        (read.id(), read.user_handle()),
        (&[1, 2, 3][..], Some(&b"user"[..]))
    );
    assert_eq!(
        (read.authenticator_data.len(), read.signature.len()),
        (37, 70)
    );
    for handle in [json!(null), json!("")] {
        let mut inner = json!({ "userHandle": handle });
        let read = AuthenticationResponse::from_json(&authentication(&json!({}), &inner)).unwrap();
        assert_eq!(read.user_handle(), None);
        inner["userHandle"] = json!(null);
    }
    let without = authentication(&json!({}), &json!({ "userHandle": null }));
    assert_eq!(
        AuthenticationResponse::from_json(&without)
            .unwrap()
            .user_handle(),
        None
    );
    for inner in [
        json!({ "userHandle": 1 }),
        json!({ "userHandle": "+" }),
        json!({ "signature": null }),
        json!({ "authenticatorData": 1 }),
    ] {
        let json = authentication(&json!({}), &inner);
        assert_eq!(
            AuthenticationResponse::from_json(&json).unwrap_err().kind(),
            "response",
            "{inner}"
        );
    }
    let given = AuthenticationResponse::new(&[1], b"{}", &[1; 37], &[2], None);
    assert_eq!(given.user_handle(), None);
}
