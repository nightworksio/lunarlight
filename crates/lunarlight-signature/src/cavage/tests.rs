//! The signing string, and what a receiver demands of a signature.

use lunarlight_testkit::StoppedClock;

use super::*;

pub(crate) const DATE_SENT: &str = "Fri, 15 Jan 2027 08:00:00 GMT";
pub(crate) const BODY: &[u8] = b"{\"type\":\"Follow\"}";
pub(crate) const DIGEST_SENT: &str = "SHA-256=GYwYnH3BiO6aICFt0ThC5bUIJ4byvqdpWtR8m5fNkww=";
pub(crate) const SIGNED: &str = r#"keyId="https://social.example/users/ana#main-key",algorithm="rsa-sha256",headers="(request-target) host date digest",signature="AAE=""#;

pub(crate) fn sent(signature: &str) -> Headers {
    Headers::received([
        ("Host", "inbox.example"),
        ("Date", DATE_SENT),
        ("Digest", DIGEST_SENT),
        ("Signature", signature),
    ])
}

pub(crate) fn request(headers: &Headers) -> Request<'_> {
    Request {
        method: "POST",
        target: "https://inbox.example/inbox",
        headers,
    }
}

fn at(text: &str) -> StoppedClock {
    StoppedClock::at(text.parse().unwrap())
}

fn text(string: &Secret<Vec<u8>>) -> String {
    String::from_utf8(string.expose().clone()).unwrap()
}

/// The signing string of the request `signature` is sent with.
fn string(signature: &str) -> Result<String, CheckError> {
    let headers = sent(signature);
    Presented::find(&headers, Bounds::new())?
        .signing_string(&request(&headers))
        .map(|string| text(&string))
}

#[test]
fn the_signing_string_is_a_line_for_each_name_the_signature_covers() {
    assert_eq!(
        string(SIGNED).unwrap(),
        format!(
            "(request-target): post /inbox\nhost: inbox.example\ndate: {DATE_SENT}\ndigest: {DIGEST_SENT}"
        )
    );
    let headers = sent(SIGNED);
    let presented = Presented::find(&headers, Bounds::new()).unwrap();
    assert_eq!(
        presented.input().key_id(),
        "https://social.example/users/ana#main-key"
    );
    assert_eq!(
        presented.input().algorithm(),
        Some(AlgorithmName::RsaSha256)
    );
    assert_eq!(
        presented.input().covered(),
        ["(request-target)", "host", "date", "digest"]
    );
    assert_eq!(presented.signature(), [0x00, 0x01]);
    assert_eq!(
        (presented.input().created(), presented.input().expires()),
        (None, None)
    );
}

#[test]
fn the_target_is_the_method_in_lower_case_and_the_path_and_query_as_sent() {
    let headers = Headers::new();
    let input = Input::new("k", [REQUEST_TARGET]);
    for (method, target, line) in [
        ("GET", "https://a.example", "get /"),
        (
            "Post",
            "https://a.example/In%62ox/../x",
            "post /In%62ox/../x",
        ),
        ("DELETE", "http://A.example:8080/a?b=C&d", "delete /a?b=C&d"),
        ("get", "https://a.example/a?", "get /a?"),
        ("GET", "https://a.example/a#fragment", "get /a"),
    ] {
        let request = Request {
            method,
            target,
            headers: &headers,
        };
        assert_eq!(
            input.signing_string(&request).map(|string| text(&string)),
            Ok(format!("(request-target): {line}")),
            "{target}"
        );
    }
    for target in ["/inbox", "https://user@a.example/", ""] {
        let request = Request {
            method: "GET",
            target,
            headers: &headers,
        };
        assert_eq!(
            input.signing_string(&request),
            Err(CheckError::Target),
            "{target}"
        );
    }
    let request = Request {
        method: "GET\nhost: b.example",
        target: "https://a.example/",
        headers: &headers,
    };
    assert_eq!(
        input.signing_string(&request),
        Err(CheckError::Broken {
            name: REQUEST_TARGET.to_owned()
        })
    );
}

#[test]
fn a_header_is_covered_by_its_name_in_lower_case_with_every_line_of_it() {
    let headers = Headers::received([
        ("X-List", " a "),
        ("Accept", "text/html"),
        ("x-list", "b\t"),
        ("X-Empty", ""),
    ]);
    let request = request(&headers);
    let input = Input::new("k", ["X-LIST", "x-empty", "Accept"]);
    assert_eq!(input.covered(), ["x-list", "x-empty", "accept"]);
    assert_eq!(
        input.signing_string(&request).map(|string| text(&string)),
        Ok("x-list: a, b\nx-empty: \naccept: text/html".to_owned())
    );
    assert_eq!(
        Input::new("k", ["accept", "x-gone"]).signing_string(&request),
        Err(CheckError::Missing {
            name: "x-gone".to_owned()
        })
    );
    // Only one received is held so, as a header given is not.
    let broken = Headers::received([("X-Broken", "a\r\nb: c")]);
    assert_eq!(
        Input::new("k", ["x-broken"]).signing_string(&self::request(&broken)),
        Err(CheckError::Broken {
            name: "x-broken".to_owned()
        })
    );
}

#[test]
fn a_signature_s_own_times_are_covered_as_they_are_written() {
    let headers = Headers::new();
    let request = request(&headers);
    let made: Timestamp = "2027-01-15T08:00:00.9Z".parse().unwrap();
    let input = Input::new("k", [CREATED, EXPIRES])
        .with_created(made)
        .with_expires(made + SignedDuration::from_mins(5));
    assert_eq!(
        input.signing_string(&request).map(|string| text(&string)),
        Ok("(created): 1800000000\n(expires): 1800000300".to_owned())
    );
    assert_eq!(input.created(), Some(made));
    for (covered, name) in [([CREATED], CREATED), ([EXPIRES], EXPIRES)] {
        assert_eq!(
            Input::new("k", covered).signing_string(&request),
            Err(CheckError::Missing {
                name: name.to_owned()
            })
        );
    }
    // A fraction is signed as it is written.
    assert_eq!(
        string(
            r#"keyId="k",created=1800000000.25,expires="1800000300.5",headers="(created) (expires)",signature="AAE=""#
        ),
        Ok("(created): 1800000000.25\n(expires): 1800000300.5".to_owned())
    );
    // The names that say the algorithm are older than the times.
    for named in [
        AlgorithmName::RsaSha256,
        AlgorithmName::HmacSha256,
        AlgorithmName::EcdsaSha256,
    ] {
        for covered in [CREATED, EXPIRES] {
            assert_eq!(
                input
                    .clone()
                    .with_algorithm(named)
                    .signing_string(&request)
                    .map(|_| ()),
                Err(CheckError::Legacy),
                "{named:?}"
            );
            let alone = Input::new("k", [covered]).with_algorithm(named);
            assert_eq!(alone.signing_string(&request), Err(CheckError::Legacy));
        }
    }
    assert!(
        input
            .with_algorithm(AlgorithmName::Hs2019)
            .signing_string(&request)
            .is_ok()
    );
}

/// A time is written as the whole second it is in, rounded down, so that
/// half a second before 1970 is in the last second before it.
#[test]
fn a_signature_s_own_times_are_the_whole_seconds_they_are_in_before_1970_too() {
    let headers = Headers::new();
    let request = request(&headers);
    let input = Input::new("k", [CREATED, EXPIRES])
        .with_created(Timestamp::new(0, -500_000_000).unwrap())
        .with_expires(Timestamp::new(1, -500_000_000).unwrap());
    assert_eq!(
        input.signing_string(&request).map(|string| text(&string)),
        Ok("(created): -1\n(expires): 0".to_owned())
    );
}

#[test]
fn a_name_that_names_nothing_is_refused() {
    let headers = sent(SIGNED);
    let request = request(&headers);
    assert_eq!(
        Input::new("k", [""; 0]).signing_string(&request),
        Err(CheckError::Nothing)
    );
    assert_eq!(
        Input::new("k", ["(algorithm)"]).signing_string(&request),
        Err(CheckError::Component)
    );
    for name in ["", "x y", "x:y", "x\ny", "h\u{e9}"] {
        assert_eq!(
            Input::new("k", [name]).signing_string(&request),
            Err(CheckError::Malformed { field: SIGNATURE }),
            "{name:?}"
        );
    }
}

#[test]
fn a_name_in_parentheses_the_sender_sends_as_a_header_is_never_read() {
    // Received as they were sent: no name in parentheses is a header given
    // to a request.
    let headers = Headers::received(
        sent(SIGNED)
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().to_string()))
            .chain([
                ("(request-target)".to_owned(), "get /elsewhere".to_owned()),
                ("(created)".to_owned(), "1".to_owned()),
            ]),
    );
    assert_eq!(headers.iter().count(), 6);
    let presented = Presented::find(&headers, Bounds::new()).unwrap();
    assert!(
        text(&presented.signing_string(&request(&headers)).unwrap())
            .starts_with("(request-target): post /inbox\n")
    );
    let created = SIGNED.replace("(request-target) host", "(request-target) (created) host");
    let created = created.replace(r#"algorithm="rsa-sha256","#, "");
    assert_eq!(
        string(&created),
        Err(CheckError::Missing {
            name: CREATED.to_owned()
        })
    );
}

fn meets(signature: &str, demands: &Demands<'_>, now: &str) -> Result<(), CheckError> {
    let headers = sent(signature);
    Presented::find(&headers, Bounds::new())?
        .meets(demands, &request(&headers), &at(now))
        .map(drop)
}

const WANTED: [&str; 4] = [REQUEST_TARGET, "host", "date", "digest"];

#[test]
fn a_signature_must_cover_what_the_receiver_demands() {
    let demands = Demands::new(&WANTED);
    assert_eq!(
        demands,
        Demands {
            covered: &WANTED,
            skew: SignedDuration::from_secs(60),
            longest: SignedDuration::from_secs(300),
        }
    );
    assert_eq!(meets(SIGNED, &demands, "2027-01-15T08:00:00Z"), Ok(()));
    for (dropped, name) in [
        ("(request-target) ", "(request-target)"),
        ("host ", "host"),
        ("date ", "date"),
        (" digest", "digest"),
    ] {
        assert_eq!(
            meets(
                &SIGNED.replace(dropped, ""),
                &demands,
                "2027-01-15T08:00:00Z"
            ),
            Err(CheckError::Uncovered {
                name: name.to_owned()
            })
        );
    }
    // A signature that names no headers covers its date alone.
    let defaulted = SIGNED.replace(r#"headers="(request-target) host date digest","#, "");
    assert_eq!(
        meets(&defaulted, &demands, "2027-01-15T08:00:00Z"),
        Err(CheckError::Uncovered {
            name: "(request-target)".to_owned()
        })
    );
    assert_eq!(
        meets(&defaulted, &Demands::new(&["date"]), "2027-01-15T08:00:00Z"),
        Ok(())
    );
    assert_eq!(
        meets(&defaulted, &Demands::new(&[]), "2027-01-15T08:00:00Z"),
        Ok(())
    );
}

#[test]
fn a_signature_dated_outside_the_window_is_refused() {
    let demands = Demands::new(&[]);
    for (now, met) in [
        // Dated a minute and a second ahead of now.
        ("2027-01-15T07:58:59Z", Err(CheckError::Early)),
        ("2027-01-15T07:59:00Z", Ok(())),
        ("2027-01-15T08:00:00Z", Ok(())),
        // Five minutes old, and the skew.
        ("2027-01-15T08:06:00Z", Ok(())),
        ("2027-01-15T08:06:01Z", Err(CheckError::Stale)),
    ] {
        assert_eq!(meets(SIGNED, &demands, now), met, "{now}");
    }
    let exact = Demands {
        skew: SignedDuration::ZERO,
        longest: SignedDuration::from_secs(10),
        ..demands
    };
    for (now, met) in [
        ("2027-01-15T07:59:59Z", Err(CheckError::Early)),
        ("2027-01-15T08:00:00Z", Ok(())),
        ("2027-01-15T08:00:10Z", Ok(())),
        ("2027-01-15T08:00:11Z", Err(CheckError::Stale)),
    ] {
        assert_eq!(meets(SIGNED, &exact, now), met, "{now}");
    }
}

#[test]
fn a_date_that_is_none_or_is_not_there_is_refused() {
    let demands = Demands::new(&[]);
    let now = at("2027-01-15T08:00:00Z");
    let mut headers = sent(SIGNED);
    headers.set("Date", "yesterday".into());
    let presented = Presented::find(&headers, Bounds::new()).unwrap();
    assert_eq!(
        presented.meets(&demands, &request(&headers), &now),
        Err(CheckError::Malformed { field: DATE })
    );
    // A date received with white space about it is read without it.
    let spaced = format!("  {DATE_SENT} ");
    let padded = Headers::received([
        ("Host", "inbox.example"),
        ("Date", spaced.as_str()),
        ("Digest", DIGEST_SENT),
        ("Signature", SIGNED),
    ]);
    assert_eq!(
        presented
            .meets(&demands, &request(&padded), &now)
            .map(|met| met.presented() == &presented),
        Ok(true)
    );
    let undated = Headers::received([("Signature", SIGNED)]);
    assert_eq!(
        presented.meets(&demands, &request(&undated), &now),
        Err(CheckError::Missing {
            name: DATE.to_owned()
        })
    );
}

#[test]
fn a_signature_that_covers_when_it_was_made_is_held_to_that() {
    let demands = Demands::new(&[]);
    // Made at 08:00:00, expiring at 08:02:00; the Date header says 08:00:00
    // and is not looked at.
    let created = r#"keyId="k",algorithm="hs2019",created=1800000000,expires=1800000120,headers="(created) (expires)",signature="AAE=""#;
    for (now, met) in [
        ("2027-01-15T07:58:59Z", Err(CheckError::Early)),
        ("2027-01-15T07:59:00Z", Ok(())),
        ("2027-01-15T08:03:00Z", Ok(())),
        ("2027-01-15T08:03:01Z", Err(CheckError::Expired)),
    ] {
        assert_eq!(meets(created, &demands, now), met, "{now}");
    }
    let lasting = created.replace("expires=1800000120,", "");
    let lasting = lasting.replace(" (expires)", "");
    assert_eq!(meets(&lasting, &demands, "2027-01-15T08:06:00Z"), Ok(()));
    assert_eq!(
        meets(&lasting, &demands, "2027-01-15T08:06:01Z"),
        Err(CheckError::Stale)
    );
    // A signature that names no headers and says when it was made covers
    // that.
    let unnamed = r#"keyId="k",created=1800000000,signature="AAE=""#;
    assert_eq!(meets(unnamed, &demands, "2027-01-15T08:06:00Z"), Ok(()));
    assert_eq!(
        meets(unnamed, &demands, "2027-01-15T08:06:01Z"),
        Err(CheckError::Stale)
    );
    assert_eq!(
        meets(unnamed, &Demands::new(&[CREATED]), "2027-01-15T08:00:00Z"),
        Ok(())
    );
    // A time the signature does not cover is not when it was signed, and
    // is still held to now.
    let uncovered =
        r#"keyId="k",created=1800000000,expires=1800000120,headers="host",signature="AAE=""#;
    assert_eq!(
        meets(uncovered, &demands, "2027-01-15T08:00:00Z"),
        Err(CheckError::Undated)
    );
    assert_eq!(
        meets(uncovered, &demands, "2027-01-15T07:58:59Z"),
        Err(CheckError::Early)
    );
    assert_eq!(
        meets(uncovered, &demands, "2027-01-15T08:03:01Z"),
        Err(CheckError::Expired)
    );
    // The date is the time where both are there and only it is covered,
    // and a covered `(created)` wins over a covered date.
    let dated = r#"keyId="k",created=1800000200,headers="date",signature="AAE=""#;
    assert_eq!(meets(dated, &demands, "2027-01-15T08:03:20Z"), Ok(()));
    assert_eq!(
        meets(dated, &demands, "2027-01-15T08:06:01Z"),
        Err(CheckError::Stale)
    );
    let both = r#"keyId="k",created=1800000200,headers="date (created)",signature="AAE=""#;
    assert_eq!(meets(both, &demands, "2027-01-15T08:09:20Z"), Ok(()));
    // Covering `(created)` without saying it is covering no time.
    let built = Presented {
        input: Input::new("k", [CREATED]),
        signature: vec![1],
    };
    let headers = sent(SIGNED);
    assert_eq!(
        built.meets(&demands, &request(&headers), &at("2027-01-15T08:00:00Z")),
        Err(CheckError::Undated)
    );
}

#[test]
fn the_names_of_the_registry_mean_their_algorithms() {
    for (named, name, algorithm) in [
        (AlgorithmName::Hs2019, "hs2019", None),
        (
            AlgorithmName::RsaSha256,
            "rsa-sha256",
            Some(Algorithm::RsaPkcs1Sha256),
        ),
        (
            AlgorithmName::HmacSha256,
            "hmac-sha256",
            Some(Algorithm::HmacSha256),
        ),
        (
            AlgorithmName::EcdsaSha256,
            "ecdsa-sha256",
            Some(Algorithm::EcdsaP256Sha256),
        ),
    ] {
        assert_eq!(named.name(), name);
        assert_eq!(AlgorithmName::named(name), Some(named));
        assert_eq!(named.algorithm(), algorithm);
    }
    assert_eq!(AlgorithmName::ALL.len(), 4);
    for name in ["rsa-sha1", "RSA-SHA256", "rsa-sha512", ""] {
        assert_eq!(AlgorithmName::named(name), None, "{name}");
    }
}

#[test]
fn the_default_bounds_are_a_header_of_8192_bytes_covering_16_names() {
    assert_eq!(
        Bounds::default(),
        Bounds {
            most: 8192,
            covered: 16
        }
    );
    assert_eq!(Bounds::new(), Bounds::default());
}

#[test]
fn every_refusal_has_a_name_and_reads_as_a_sentence() {
    let name = || "host".to_owned();
    for (refused, named, text) in [
        (
            CheckError::Unsigned,
            "unsigned",
            "the request carries no Signature header",
        ),
        (
            CheckError::TooLong { most: 8 },
            "too_long",
            "the Signature header holds more than the 8 bytes read",
        ),
        (
            CheckError::TooLong { most: 1 },
            "too_long",
            "the Signature header holds more than the 1 byte read",
        ),
        (
            CheckError::Malformed { field: DATE },
            "malformed",
            "the date header is not in its form",
        ),
        (
            CheckError::Algorithm,
            "algorithm",
            "the signature names an algorithm that is not read",
        ),
        (
            CheckError::TooMany { most: 4 },
            "too_many",
            "the signature covers more than the 4 names read",
        ),
        (
            CheckError::TooMany { most: 1 },
            "too_many",
            "the signature covers more than the 1 name read",
        ),
        (
            CheckError::Component,
            "component",
            "the signature covers a name in parentheses that is not known",
        ),
        (
            CheckError::Nothing,
            "nothing",
            "the signature covers nothing",
        ),
        (
            CheckError::KeyId,
            "key_id",
            "the key's id cannot be written in a header",
        ),
        (
            CheckError::Missing { name: name() },
            "missing",
            "the request has no host, which the signature covers",
        ),
        (
            CheckError::Broken { name: name() },
            "broken",
            "the request's host holds a line break, so it cannot be signed",
        ),
        (
            CheckError::Target,
            "target",
            "the request's target is not an absolute URI with a host and no user information",
        ),
        (
            CheckError::Legacy,
            "legacy",
            "the signature covers its own times under an algorithm name older than them",
        ),
        (
            CheckError::Uncovered { name: name() },
            "uncovered",
            "the signature does not cover host",
        ),
        (
            CheckError::Undated,
            "undated",
            "the signature covers no time it was made at",
        ),
        (
            CheckError::Early,
            "early",
            "the signature was made later than now",
        ),
        (CheckError::Expired, "expired", "the signature has expired"),
        (
            CheckError::Stale,
            "stale",
            "the signature was made too long ago, so it is taken for a replay; check that the sender's clock and the receiver's are set right",
        ),
    ] {
        assert_eq!(refused.kind(), named);
        assert_eq!(refused.to_string(), text);
    }
}
