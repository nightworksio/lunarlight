use lunarlight_testkit::FakeRandom;
use serde_json::json;

use super::*;
use crate::MOST_LIFETIME;
use crate::testing::{NONE, SELF, hex, now, party};

/// The options `begun` writes, read as JSON.
fn options(begun: &Begun) -> Value {
    serde_json::from_str(begun.options()).unwrap()
}

#[test]
fn a_registration_begins_with_a_challenge_and_the_options_that_ask_for_a_passkey() {
    let party = party(r#""discoverable":"required","algorithms":[-8,-7],"lifetime":120"#);
    let excluded = SELF.record(&crate::testing::party(""));
    let mut reachable = excluded.clone();
    reachable.transports = vec!["usb".to_owned()];
    let user = User::new(b"user", "alice@example.org", "Alice");
    let begun = party
        .begin_registration(
            &FakeRandom::of([7; 32]),
            now(),
            &user,
            &[excluded.clone(), reachable],
        )
        .unwrap();
    let id = crate::encoding::encoded(excluded.id());
    assert_eq!(
        options(&begun),
        json!({
            "attestation": "none",
            "authenticatorSelection": {
                "requireResidentKey": true,
                "residentKey": "required",
                "userVerification": "required",
            },
            "challenge": crate::encoding::encoded(&[7; 32]),
            "excludeCredentials": [
                { "id": id, "type": "public-key" },
                { "id": id, "transports": ["usb"], "type": "public-key" },
            ],
            "extensions": { "credProps": true },
            "pubKeyCredParams": [
                { "alg": -8, "type": "public-key" },
                { "alg": -7, "type": "public-key" },
            ],
            "rp": { "id": "example.org", "name": "Example" },
            "timeout": 120_000,
            "user": { "displayName": "Alice", "id": "dXNlcg", "name": "alice@example.org" },
        })
    );
    let ceremony = begun.ceremony().clone();
    assert!(ceremony.is_registration());
    assert_eq!(ceremony.issued(), now().as_second());
    assert_eq!(ceremony.user(), Some(&b"user"[..]));
    assert_eq!(ceremony.allowed(), None);
    assert_eq!(ceremony.challenge(), [7; 32]);
    assert_eq!(
        ceremony.to_json(),
        format!(
            r#"{{"challenge":"{}","issued":1800000000,"type":"registration","user":"dXNlcg"}}"#,
            crate::encoding::encoded(&[7; 32])
        )
    );
    assert_eq!(
        Ceremony::from_json(ceremony.to_json().as_bytes()),
        Ok(ceremony.clone())
    );
    assert_eq!(
        format!("{ceremony:?}"),
        "Ceremony { registration: true, issued: 1800000000, .. }"
    );
    let (written, kept) = begun.into_parts();
    assert_eq!((written.is_empty(), kept), (false, ceremony));
}

#[test]
fn an_authentication_begins_with_the_passkeys_it_allows_or_none() {
    let party = party("");
    let record = NONE.record(&crate::testing::party(r#""user_verification":"preferred""#));
    let begun = party
        .begin_authentication(
            &FakeRandom::of([9; 32]),
            now(),
            std::slice::from_ref(&record),
        )
        .unwrap();
    assert_eq!(
        options(&begun),
        json!({
            "allowCredentials": [{ "id": crate::encoding::encoded(record.id()), "type": "public-key" }],
            "challenge": crate::encoding::encoded(&[9; 32]),
            "rpId": "example.org",
            "timeout": 300_000,
            "userVerification": "required",
        })
    );
    let ceremony = begun.ceremony();
    assert!(!ceremony.is_registration());
    assert_eq!(ceremony.user(), None);
    assert_eq!(ceremony.allowed(), Some(&[record.id().to_vec()][..]));
    assert_eq!(
        Ceremony::from_json(ceremony.to_json().as_bytes()).as_ref(),
        Ok(ceremony)
    );
    let anyone = party
        .begin_authentication(&FakeRandom::of([9; 32]), now(), &[])
        .unwrap();
    assert_eq!(options(&anyone)["allowCredentials"], json!([]));
    assert_eq!(
        anyone.ceremony().to_json(),
        format!(
            r#"{{"allowed":[],"challenge":"{}","issued":1800000000,"type":"authentication"}}"#,
            crate::encoding::encoded(&[9; 32])
        )
    );
}

#[test]
fn a_ceremony_is_not_begun_for_a_user_out_of_bounds_too_many_passkeys_or_no_random_bytes() {
    let party = party("");
    let random = || FakeRandom::of([1; 32]);
    let begun = |user: User<'_>| {
        party
            .begin_registration(&random(), now(), &user, &[])
            .map_err(|error| error.kind())
    };
    let handle = [1; MOST_USER_BYTES];
    let name = "n".repeat(MOST_NAME_BYTES);
    begun(User::new(&handle, &name, &name)).unwrap();
    begun(User::new(b"u", "n", "")).unwrap();
    assert_eq!(begun(User::new(b"", "n", "")), Err("user"));
    assert_eq!(
        begun(User::new(&[1; MOST_USER_BYTES + 1], "n", "")),
        Err("user")
    );
    assert_eq!(begun(User::new(b"u", "", "")), Err("user"));
    assert_eq!(begun(User::new(b"u", &format!("{name}n"), "")), Err("user"));
    assert_eq!(
        begun(User::new(b"u", "n", &format!("{name}n"))),
        Err("user")
    );
    let record = SELF.record(&party);
    let many = vec![record; MOST_LISTED + 1];
    let user = User::new(b"u", "n", "");
    assert_eq!(
        party
            .begin_registration(&random(), now(), &user, &many)
            .unwrap_err()
            .kind(),
        "listed"
    );
    assert_eq!(
        party
            .begin_authentication(&random(), now(), &many)
            .unwrap_err()
            .kind(),
        "listed"
    );
    party
        .begin_authentication(&random(), now(), &many[1..])
        .unwrap();
    assert_eq!(
        party
            .begin_authentication(&FakeRandom::of([1; 31]), now(), &[])
            .unwrap_err()
            .kind(),
        "random"
    );
    assert_eq!(
        party
            .begin_registration(&FakeRandom::of([]), now(), &user, &[])
            .unwrap_err()
            .kind(),
        "random"
    );
}

#[test]
fn a_ceremony_that_cannot_be_read_back_is_refused() {
    let challenge = crate::encoding::encoded(&[1; 16]);
    let id = crate::encoding::encoded(&[2; MOST_ID_BYTES]);
    let good = [
        format!(
            r#"{{"challenge":"{challenge}","issued":-5,"type":"registration","user":"dQ","more":1}}"#
        ),
        format!(
            r#"{{"challenge":"{challenge}","issued":{},"type":"registration","user":"dQ"}}"#,
            jiff::Timestamp::MIN.as_second()
        ),
        format!(
            r#"{{"allowed":["{id}"],"challenge":"{}","issued":0,"type":"authentication"}}"#,
            crate::encoding::encoded(&[1; 64])
        ),
    ];
    // As many passkeys as are listed, and a ceremony of the most bytes,
    // are read.
    let most = vec![format!("\"{id}\""); MOST_LISTED].join(",");
    let listed = format!(
        r#"{{"allowed":[{most}],"challenge":"{challenge}","issued":0,"type":"authentication"}}"#
    );
    let longest = format!(
        "{}{}",
        good[0],
        " ".repeat(MOST_CEREMONY_BYTES - good[0].len())
    );
    for json in good.iter().chain([&listed, &longest]) {
        Ceremony::from_json(json.as_bytes()).unwrap();
    }
    let ids = vec![format!("\"{id}\""); MOST_LISTED + 1].join(",");
    let wrong = [
        "[]".to_owned(),
        "{".to_owned(),
        format!(
            r#"{{"challenge":"{}","issued":0,"type":"registration","user":"dQ"}}"#,
            crate::encoding::encoded(&[1; 15])
        ),
        format!(
            r#"{{"challenge":"{}","issued":0,"type":"registration","user":"dQ"}}"#,
            crate::encoding::encoded(&[1; MOST_CHALLENGE_BYTES + 1])
        ),
        format!(r#"{{"challenge":"{challenge}=","issued":0,"type":"registration","user":"dQ"}}"#),
        format!(r#"{{"challenge":"{challenge}","issued":0.5,"type":"registration","user":"dQ"}}"#),
        format!(r#"{{"challenge":"{challenge}","issued":1.0,"type":"registration","user":"dQ"}}"#),
        format!(r#"{{"challenge":"{challenge}","issued":1e3,"type":"registration","user":"dQ"}}"#),
        format!(r#"{{"challenge":"{challenge}","issued":-0,"type":"registration","user":"dQ"}}"#),
        format!(
            r#"{{"challenge":"{challenge}","issued":{},"type":"registration","user":"dQ"}}"#,
            jiff::Timestamp::MAX.as_second() + 1
        ),
        format!(
            r#"{{"challenge":"{challenge}","issued":{},"type":"registration","user":"dQ"}}"#,
            jiff::Timestamp::MIN.as_second() - 1
        ),
        format!(r#"{{"challenge":"{challenge}","issued":0,"type":"signing","user":"dQ"}}"#),
        format!(r#"{{"challenge":"{challenge}","issued":0,"type":"registration","user":""}}"#),
        format!(r#"{{"challenge":"{challenge}","issued":0,"type":"registration"}}"#),
        format!(
            r#"{{"challenge":"{challenge}","issued":0,"type":"registration","user":"{}"}}"#,
            crate::encoding::encoded(&[1; MOST_CHALLENGE_BYTES + 1])
        ),
        format!(r#"{{"challenge":"{challenge}","issued":0,"type":"authentication"}}"#),
        format!(
            r#"{{"allowed":[""],"challenge":"{challenge}","issued":0,"type":"authentication"}}"#
        ),
        format!(
            r#"{{"allowed":["{}"],"challenge":"{challenge}","issued":0,"type":"authentication"}}"#,
            crate::encoding::encoded(&[2; MOST_ID_BYTES + 1])
        ),
        format!(
            r#"{{"allowed":[{ids}],"challenge":"{challenge}","issued":0,"type":"authentication"}}"#
        ),
        format!(r#"{{"allowed":"","challenge":"{challenge}","issued":0,"type":"authentication"}}"#),
        " ".repeat(MOST_CEREMONY_BYTES + 1),
        format!("{longest} "),
    ];
    for json in wrong {
        assert_eq!(
            Ceremony::from_json(json.as_bytes()).unwrap_err().kind(),
            "ceremony",
            "{json:.80}"
        );
    }
    assert_eq!(hex("01"), [1]);
}

#[test]
fn a_challenge_stands_for_its_lifetime_and_its_last_second() {
    let ceremony = SELF.registering();
    let at = |seconds: i64| jiff::Timestamp::from_second(now().as_second() + seconds).unwrap();
    assert_eq!(ceremony.stands(30, at(30)), Ok(()));
    assert_eq!(ceremony.stands(30, at(-30)), Ok(()));
    assert_eq!(ceremony.stands(30, at(31)), Err(Error::new(Kind::Expired)));
}

#[test]
fn a_challenge_issued_ahead_of_now_stands_only_within_the_skew() {
    let ceremony = SELF.registering();
    let skew = i64::from(MOST_SKEW);
    let at = |seconds: i64| jiff::Timestamp::from_second(now().as_second() + seconds).unwrap();
    assert_eq!(ceremony.stands(30, at(-skew)), Ok(()));
    assert_eq!(
        ceremony.stands(30, at(-skew - 1)),
        Err(Error::new(Kind::Expired))
    );
    assert_eq!(
        ceremony.stands(MOST_LIFETIME, jiff::Timestamp::MIN),
        Err(Error::new(Kind::Expired))
    );
    let latest = jiff::Timestamp::MAX.as_second();
    let last = format!(
        r#"{{"challenge":"{}","issued":{latest},"type":"registration","user":"dQ"}}"#,
        crate::encoding::encoded(&[1; 16])
    );
    let last = Ceremony::from_json(last.as_bytes()).unwrap();
    assert_eq!(last.stands(MOST_LIFETIME, jiff::Timestamp::MAX), Ok(()));
}

#[test]
fn a_begun_ceremony_shows_neither_its_challenge_nor_its_user() {
    let random = FakeRandom::of(vec![0xab; CHALLENGE_LENGTH]);
    let user = User::new(b"handle", "ada@example.org", "Ada Lovelace");
    let begun = party("")
        .begin_registration(&random, now(), &user, &[])
        .unwrap();
    let shown = format!("{begun:?}");
    assert_eq!(
        shown,
        format!(
            "Begun {{ ceremony: Ceremony {{ registration: true, issued: {}, .. }}, .. }}",
            now().as_second()
        )
    );
    let challenge = crate::encoding::encoded(&[0xab; CHALLENGE_LENGTH]);
    for held in [challenge.as_str(), "ada@example.org", "Ada", "aGFuZGxl"] {
        assert!(begun.options().contains(held), "{held}");
        assert!(!shown.contains(held), "{held}");
    }
}
