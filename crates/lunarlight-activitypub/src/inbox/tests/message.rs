//! A delivery signed by RFC 9421.

use lunarlight_signature::message;

use super::*;

/// The headers `body` is delivered with to the inbox, signed by RFC 9421 by
/// `jwk` at `at`, as they arrive, `Host` among them.
fn delivered_by_message(jwk: &Jwk, body: &[u8], at: Timestamp) -> Headers {
    let request = delivery(INBOX, body, crate::Ids::new(), "tester/1.0").unwrap();
    let signed = answered(sign_message(
        request,
        KEY,
        &crypto(),
        jwk.private().unwrap(),
        &StoppedClock::at(at),
    ))
    .unwrap()
    .unwrap();
    let mut headers = signed.headers;
    headers.add("Host", HOST.into());
    headers
}

#[test]
fn a_delivery_signed_by_rfc_9421_is_its_actor_s() {
    for jwk in [rsa(), ed25519(), ec()] {
        let body = follow(ANA, "https://social.example/f/1");
        let headers = delivered_by_message(&jwk, &body, now());
        let input = carried_input(&headers);
        assert!(input.starts_with(&format!("{LABEL}=(")), "{input}");
        let delivery = Delivery {
            method: "POST",
            path: "/inbox",
            headers: &headers,
            body: &body,
        };
        let signed = Inbox::new(HOST)
            .check(delivery, &StoppedClock::at(now()))
            .unwrap();
        let Presented::Message(presented) = signed.presented() else {
            panic!("a delivery with a Signature-Input is signed by RFC 9421")
        };
        assert_eq!(presented.label(), LABEL);
        assert_eq!(signed.key_id(), KEY);
        assert_eq!(signed.presented().signature(), presented.signature());
        let verified = answered(signed.verify(&crypto(), &owned(&jwk, KEY), &Rules::new()))
            .unwrap()
            .unwrap();
        assert_eq!(verified.actor(), ANA);
        assert_eq!(verified.activity().kind(), "Follow");
    }
}

#[test]
fn a_delivery_signed_by_rfc_9421_is_named_by_its_base() {
    let owner = owned(&ed25519(), KEY);
    let name = |id: &str, at: Timestamp| {
        let body = follow(ANA, id);
        let headers = delivered_by_message(&ed25519(), &body, at);
        *verify(&headers, &body, &owner).unwrap().name()
    };
    let first = name("https://social.example/f/1", now());
    let later = now().checked_add(SignedDuration::from_secs(1)).unwrap();
    assert_eq!(name("https://social.example/f/1", now()), first);
    assert_ne!(name("https://social.example/f/2", now()), first);
    assert_ne!(name("https://social.example/f/1", later), first);
    // Signed by the draft, the same delivery is another signed text.
    let body = follow(ANA, "https://social.example/f/1");
    let drafted = delivered(&ed25519(), &body, now());
    assert_ne!(*verify(&drafted, &body, &owner).unwrap().name(), first);
}

/// The `Signature-Input` `headers` carry.
fn carried_input(headers: &Headers) -> String {
    headers.get("signature-input").unwrap().expose().to_string()
}

/// The headers a delivery of `body` arrives with, before it is signed.
fn arriving(body: &[u8]) -> Headers {
    let mut headers = Headers::received([
        ("Host", HOST),
        ("Content-Type", "application/activity+json"),
    ]);
    if !body.is_empty() {
        headers.add("Content-Digest", Hash::Sha256.field(body).into());
    }
    headers
}

/// `headers`, of a `POST` to `target`, signed by RFC 9421 by `jwk` over
/// what `input` covers, under `label`.
fn signed_by(
    jwk: &Jwk,
    headers: &Headers,
    target: &str,
    input: &message::Input,
    label: &str,
) -> Headers {
    let key = jwk.private().unwrap();
    let request = message::Request {
        method: "POST",
        target,
        headers,
    };
    let signature = answered(input.sign(
        &crypto(),
        algorithm(key.kind()).unwrap(),
        SigningKey::Private(key),
        &message::Message::Request(request),
    ))
    .unwrap()
    .unwrap();
    let mut signed = headers.clone();
    for (name, value) in input.fields(label, &signature).unwrap() {
        signed.add(name, value.into());
    }
    signed
}

/// What a server that signs by RFC 9421 covers of a delivery of `body`,
/// made at `at`.
fn covering(body: &[u8], at: Timestamp) -> message::Input {
    let mut components = vec![Component::Method, Component::TargetUri];
    if !body.is_empty() {
        components.push(Component::field("content-digest"));
    }
    message::Input::new(components)
        .with_created(at)
        .with_keyid(KEY)
}

/// What `inbox` answers a `POST` of `body` to `path`, with `headers`, and
/// verified with Ana's Ed25519 key.
fn answer(inbox: &Inbox, path: &str, headers: &Headers, body: &[u8]) -> Result<Verified, Error> {
    let delivery = Delivery {
        method: "POST",
        path,
        headers,
        body,
    };
    let signed = inbox.check(delivery, &StoppedClock::at(now()))?;
    answered(signed.verify(&crypto(), &owned(&ed25519(), KEY), &Rules::new())).unwrap()
}

/// What the inbox answers a delivery of `body` signed by Ana's Ed25519
/// key over `input`.
fn answer_to(input: &message::Input, body: &[u8]) -> Result<Verified, &'static str> {
    let headers = signed_by(&ed25519(), &arriving(body), INBOX, input, "sig1");
    answer(&Inbox::new(HOST), "/inbox", &headers, body).map_err(|error| error.kind())
}

#[test]
fn an_rfc_9421_signature_says_its_key_and_an_algorithm_an_actor_signs_with() {
    let body = follow(ANA, "https://social.example/f/1");
    let unnamed = message::Input::new([
        Component::Method,
        Component::TargetUri,
        Component::field("content-digest"),
    ])
    .with_created(now());
    assert_eq!(answer_to(&unnamed, &body).map(drop), Err("keyless"));
    let named = covering(&body, now()).with_alg("ed25519");
    assert_eq!(answer_to(&named, &body).unwrap().actor(), ANA);
    // An HMAC is keyed by a secret, and an actor publishes none: it is
    // refused before the key is fetched.
    // So is any other name but those an actor's key is used by.
    for (alg, expected) in [
        ("hmac-sha256", Err("algorithm")),
        ("rot13", Err("algorithm")),
        ("rsa-v1_5-sha256", Ok(())),
        ("ed25519", Ok(())),
        ("ecdsa-p256-sha256", Ok(())),
        ("ecdsa-p384-sha384", Ok(())),
    ] {
        let mut keyed = signed_by(
            &ed25519(),
            &arriving(&body),
            INBOX,
            &covering(&body, now()),
            "sig1",
        );
        let written = carried_input(&keyed).replace(";keyid", &format!(";alg=\"{alg}\";keyid"));
        keyed.set("Signature-Input", written.into());
        let delivery = Delivery {
            method: "POST",
            path: "/inbox",
            headers: &keyed,
            body: &body,
        };
        let checked = Inbox::new(HOST).check(delivery, &StoppedClock::at(now()));
        let kind = checked.map(drop).map_err(|error| error.kind());
        assert_eq!(kind, expected, "{alg}");
    }
    // The algorithm it names is held to the key's once the key is known.
    let rsa_named = covering(&body, now()).with_alg("rsa-v1_5-sha256");
    let headers = signed_by(&rsa(), &arriving(&body), INBOX, &rsa_named, "sig1");
    let refused = answer(&Inbox::new(HOST), "/inbox", &headers, &body).unwrap_err();
    assert_eq!(refused.kind(), "algorithm");
    assert!(matches!(
        refused.signature(),
        Some(DeliveryError::Message(
            message::SignatureError::Algorithm { .. }
        ))
    ));
}

#[test]
fn an_rfc_9421_signature_is_refused_for_what_it_leaves_out() {
    let body = follow(ANA, "https://social.example/f/1");
    let undigested = message::Input::new([Component::Method, Component::TargetUri])
        .with_created(now())
        .with_keyid(KEY);
    let headers = signed_by(&ed25519(), &arriving(&body), INBOX, &undigested, "sig1");
    let refused = answer(&Inbox::new(HOST), "/inbox", &headers, &body).unwrap_err();
    assert_eq!(
        refused.signature(),
        Some(&DeliveryError::Shown(message::CheckError::Uncovered {
            component: "content-digest".to_owned(),
        }))
    );
    let undated = message::Input::new([
        Component::Method,
        Component::TargetUri,
        Component::field("content-digest"),
    ])
    .with_keyid(KEY);
    assert_eq!(answer_to(&undated, &body).map(drop), Err("undated"));
    let expiring = Inbox::new(HOST).covering(["(request-target)", "host", "(expires)"]);
    let headers = signed_by(
        &ed25519(),
        &arriving(&body),
        INBOX,
        &covering(&body, now()),
        "sig1",
    );
    let refused = answer(&expiring, "/inbox", &headers, &body).unwrap_err();
    assert_eq!(refused.kind(), "unexpiring");
    let soon = now().checked_add(SignedDuration::from_mins(1)).unwrap();
    let expires = covering(&body, now()).with_expires(soon);
    let headers = signed_by(&ed25519(), &arriving(&body), INBOX, &expires, "sig1");
    assert!(answer(&expiring, "/inbox", &headers, &body).is_ok());
    // A field the inbox demands is a field it covers.
    let typed = Inbox::new(HOST).covering(["(request-target)", "host", "date", "content-type"]);
    let refused = answer(
        &typed,
        "/inbox",
        &signed_by(
            &ed25519(),
            &arriving(&body),
            INBOX,
            &covering(&body, now()),
            "sig1",
        ),
        &body,
    )
    .unwrap_err();
    assert_eq!(
        refused.signature(),
        Some(&DeliveryError::Shown(message::CheckError::Uncovered {
            component: "content-type".to_owned(),
        }))
    );
}

#[test]
fn an_rfc_9421_signature_is_taken_within_the_window_either_way() {
    let body = follow(ANA, "https://social.example/f/1");
    let at = |minutes: i64| {
        now()
            .checked_add(SignedDuration::from_mins(minutes))
            .unwrap()
    };
    for (made, expected) in [
        (at(-5), Ok(())),
        (at(5), Ok(())),
        (at(-6), Err("lasting")),
        (at(6), Err("early")),
    ] {
        assert_eq!(answer_to(&covering(&body, made), &body).map(drop), expected);
        // However long it says it lasts.
        let lasting = covering(&body, made).with_expires(at(60));
        assert_eq!(answer_to(&lasting, &body).map(drop), expected);
    }
}

#[test]
fn an_rfc_9421_signature_covers_the_target_whole_or_in_its_parts() {
    let body = follow(ANA, "https://social.example/f/1");
    let parts = |authority: bool, query: bool| {
        let mut components = vec![Component::Method, Component::Path];
        if authority {
            components.push(Component::Authority);
        }
        if query {
            components.push(Component::Query);
        }
        components.push(Component::field("content-digest"));
        message::Input::new(components)
            .with_created(now())
            .with_keyid(KEY)
    };
    let inbox = Inbox::new(HOST);
    let queried = format!("{INBOX}?page=1");
    for (path, target, authority, query, expected) in [
        ("/inbox", INBOX, true, false, Ok(())),
        ("/inbox?page=1", queried.as_str(), true, true, Ok(())),
        (
            "/inbox?page=1",
            queried.as_str(),
            true,
            false,
            Err("uncovered"),
        ),
        ("/inbox", INBOX, false, false, Err("uncovered")),
    ] {
        let input = parts(authority, query);
        let headers = signed_by(&ed25519(), &arriving(&body), target, &input, "sig1");
        let checked = answer(&inbox, path, &headers, &body).map(drop);
        assert_eq!(checked.map_err(|error| error.kind()), expected, "{path}");
    }
    // A target signed whole holds its host: one signed for another is
    // another's.
    let elsewhere = "https://elsewhere.example/inbox";
    let headers = signed_by(
        &ed25519(),
        &arriving(&body),
        elsewhere,
        &covering(&body, now()),
        "sig1",
    );
    let checked = answer(&inbox, "/inbox", &headers, &body).map(drop);
    assert_eq!(checked.map_err(|error| error.kind()), Err("forged"));
    // As by the draft, the `Host` is the inbox's own.
    let mut misdirected = signed_by(
        &ed25519(),
        &arriving(&body),
        INBOX,
        &covering(&body, now()),
        "sig1",
    );
    misdirected.set("Host", "elsewhere.example".into());
    let checked = answer(&inbox, "/inbox", &misdirected, &body).map(drop);
    assert_eq!(checked.map_err(|error| error.kind()), Err("misdirected"));
}

#[test]
fn an_rfc_9421_signature_may_cover_the_body_by_its_digest_alone() {
    let body = follow(ANA, "https://social.example/f/1");
    let mut headers = without(&arriving(&body), "content-digest");
    headers.add("Digest", cavage::digest::field(Hash::Sha256, &body).into());
    let input = message::Input::new([
        Component::Method,
        Component::TargetUri,
        Component::field("digest"),
    ])
    .with_created(now())
    .with_keyid(KEY);
    let signed = signed_by(&ed25519(), &headers, INBOX, &input, "sig1");
    assert_eq!(
        answer(&Inbox::new(HOST), "/inbox", &signed, &body)
            .unwrap()
            .actor(),
        ANA
    );
}

#[test]
fn of_rfc_9421_s_signatures_the_first_is_checked() {
    let body = follow(ANA, "https://social.example/f/1");
    let good = signed_by(
        &ed25519(),
        &arriving(&body),
        INBOX,
        &covering(&body, now()),
        "good",
    );
    let bare = message::Input::new([Component::Method])
        .with_created(now())
        .with_keyid(KEY);
    let bad = signed_by(&ed25519(), &arriving(&body), INBOX, &bare, "bad");
    let both = |first: &Headers, second: &Headers| {
        let mut headers = arriving(&body);
        for name in ["signature-input", "signature"] {
            for from in [first, second] {
                headers.add(name, from.get(name).unwrap().expose().as_str().into());
            }
        }
        answer(&Inbox::new(HOST), "/inbox", &headers, &body)
            .map(drop)
            .map_err(|error| error.kind())
    };
    assert_eq!(both(&good, &bad), Ok(()));
    assert_eq!(both(&bad, &good), Err("uncovered"));
    // A member that is no signature's input is passed over.
    let mut noted = good.clone();
    let written = format!("note=1, {}", carried_input(&good));
    noted.set("Signature-Input", written.into());
    assert!(answer(&Inbox::new(HOST), "/inbox", &noted, &body).is_ok());
    let mut none = good;
    none.set("Signature-Input", "note=1".into());
    let checked = answer(&Inbox::new(HOST), "/inbox", &none, &body).map(drop);
    assert_eq!(checked.map_err(|error| error.kind()), Err("unsigned"));
}

#[test]
fn rfc_9421_s_fields_are_read_within_the_inbox_s_bytes() {
    let body = follow(ANA, "https://social.example/f/1");
    let headers = signed_by(
        &ed25519(),
        &arriving(&body),
        INBOX,
        &covering(&body, now()),
        "sig1",
    );
    let most = carried_input(&headers).len();
    assert!(carried(&headers).len() <= most);
    let within = |most: usize| {
        let inbox = Inbox::new(HOST).bounded(Bounds { most, covered: 16 });
        answer(&inbox, "/inbox", &headers, &body)
            .map(drop)
            .map_err(|error| error.kind())
    };
    assert_eq!(within(most), Ok(()));
    assert_eq!(within(most - 1), Err("too_long"));
}

#[test]
fn a_delivery_with_no_body_signed_by_rfc_9421_needs_no_digest_and_one_with_a_body_does() {
    let headers = delivered_by_message(&rsa(), b"", now());
    assert!(headers.get("content-digest").is_none());
    assert_eq!(check(&headers, b""), Ok(()));
    assert_eq!(check(&headers, b"{}"), Err("uncovered"));
}
