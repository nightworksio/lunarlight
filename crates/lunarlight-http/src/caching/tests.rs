use super::*;

/// A minute, which the times of these tests are.
const MINUTE: Duration = Duration::from_secs(60);

/// Every directive, each that names a time naming a minute.
const EVERY: [(CacheDirective, &str); 13] = [
    (CacheDirective::Public, "public"),
    (CacheDirective::Private, "private"),
    (CacheDirective::NoStore, "no-store"),
    (CacheDirective::NoCache, "no-cache"),
    (CacheDirective::NoTransform, "no-transform"),
    (CacheDirective::MustRevalidate, "must-revalidate"),
    (CacheDirective::ProxyRevalidate, "proxy-revalidate"),
    (CacheDirective::MustUnderstand, "must-understand"),
    (CacheDirective::Immutable, "immutable"),
    (CacheDirective::MaxAge(MINUTE), "max-age=60"),
    (CacheDirective::SharedMaxAge(MINUTE), "s-maxage=60"),
    (
        CacheDirective::StaleWhileRevalidate(MINUTE),
        "stale-while-revalidate=60",
    ),
    (CacheDirective::StaleIfError(MINUTE), "stale-if-error=60"),
];

/// The directive named `name`, of a minute where it names a time.
fn named(name: &str) -> CacheDirective {
    let mut every = EVERY.iter().map(|(directive, _)| *directive);
    every.find(|directive| directive.name() == name).unwrap()
}

#[test]
fn each_directive_is_written_and_read_by_its_name_and_its_seconds() {
    for (directive, text) in EVERY {
        let kept = CacheControl::new([directive]).unwrap();
        assert_eq!(kept.to_string(), text);
        assert_eq!(CacheControl::read(text), Some(kept));
        assert_eq!(text.split('=').next(), Some(directive.name()));
        assert_eq!(directive.seconds().is_some(), text.contains('='), "{text}");
    }
}

#[test]
fn a_time_is_whole_seconds_and_2_to_the_31st_at_most() {
    let written = |time| CacheDirective::MaxAge(time).to_string();
    assert_eq!(written(Duration::ZERO), "max-age=0");
    assert_eq!(written(Duration::from_millis(1999)), "max-age=1");
    let most = Duration::from_secs(MOST_SECONDS);
    assert_eq!(written(most), "max-age=2147483648");
    assert_eq!(
        written(Duration::from_secs(MOST_SECONDS + 1)),
        "max-age=2147483648"
    );
    assert_eq!(
        written(Duration::from_secs(MOST_SECONDS - 1)),
        "max-age=2147483647"
    );
    let kept = CacheControl::new([CacheDirective::MaxAge(most)]).ok();
    for text in [
        "max-age=2147483648",
        "max-age=2147483649",
        "max-age=99999999999999999999999",
    ] {
        assert_eq!(CacheControl::read(text), kept, "{text}");
    }
}

#[test]
fn a_value_keeps_the_order_it_was_given_in() {
    let kept = CacheControl::new(["max-age", "public", "immutable"].map(named)).unwrap();
    assert_eq!(kept.to_string(), "max-age=60, public, immutable");
    assert_eq!(
        kept.directives(),
        ["max-age", "public", "immutable"].map(named)
    );
    assert!(kept.holds("max-age"));
    assert!(!kept.holds("max-age=60"));
    assert!(!kept.holds("private"));
    let again = CacheControl::read(" Max-Age=060 ,PUBLIC\t,immutable ");
    assert_eq!(again, Some(kept));
}

#[test]
fn what_is_empty_said_twice_or_contradicts_is_refused() {
    assert_eq!(CacheControl::new([]), Err(CacheControlError::Empty));
    let twice = CacheControl::new([
        CacheDirective::MaxAge(MINUTE),
        CacheDirective::Public,
        CacheDirective::MaxAge(Duration::ZERO),
    ]);
    assert_eq!(twice, Err(CacheControlError::Repeated { name: "max-age" }));
    for (one, other) in CONTRADICTIONS {
        let refused = Err(CacheControlError::Contradiction { one, other });
        assert_eq!(CacheControl::new([one, other].map(named)), refused);
        assert_eq!(CacheControl::new([other, one].map(named)), refused);
    }
}

#[test]
fn every_pair_that_is_not_listed_is_let_be() {
    for (one, _) in EVERY {
        for (other, _) in EVERY {
            let (one, other) = (one.name(), other.name());
            let opposed = CONTRADICTIONS.contains(&(one, other))
                || CONTRADICTIONS.contains(&(other, one))
                || one == other;
            let kept = CacheControl::new([one, other].map(named));
            assert_eq!(kept.is_err(), opposed, "{one}, {other}");
        }
    }
}

#[test]
fn a_no_store_beside_a_must_understand_contradicts_nothing() {
    let kept = |names: [&str; 3]| CacheControl::new(names.map(named));
    assert!(kept(["must-understand", "no-store", "max-age"]).is_ok());
    assert!(kept(["public", "no-store", "must-understand"]).is_ok());
    // Whatever else contradicts still does.
    assert_eq!(
        kept(["must-understand", "public", "private"]),
        Err(CacheControlError::Contradiction {
            one: "public",
            other: "private"
        })
    );
}

#[test]
fn a_value_this_does_not_write_is_not_read() {
    for none in [
        "",
        ",",
        "public,",
        "publicly",
        "max-age",
        "max-age=",
        "max-age=-1",
        "max-age=1.5",
        "max-age=\"60\"",
        "max-age =60",
        "public=1",
        "private=\"set-cookie\"",
        "public, public",
        "public, private",
        "max-age=60; public",
        "x-kept",
    ] {
        assert_eq!(CacheControl::read(none), None, "{none:?}");
    }
}

#[test]
fn an_answer_that_is_not_kept_is_private_and_not_stored() {
    let unkept = CacheControl::unkept();
    assert_eq!(unkept.to_string(), "private, no-store");
    assert_eq!(CacheControl::read("private, no-store"), Some(unkept));
}

#[test]
fn an_answer_kept_by_its_client_alone_says_nothing_to_a_shared_cache() {
    let unshared = |text| CacheControl::read(text).unwrap().unshared().to_string();
    for (text, own) in [
        ("public", "private"),
        ("no-store", "private, no-store"),
        ("private, no-store", "private, no-store"),
        ("max-age=60, private", "max-age=60, private"),
        (
            "public, max-age=60, s-maxage=600, proxy-revalidate, no-transform",
            "private, max-age=60, no-transform",
        ),
    ] {
        assert_eq!(unshared(text), own);
    }
}

#[test]
fn each_error_is_its_kind_and_a_sentence() {
    let contradiction = CacheControlError::Contradiction {
        one: "public",
        other: "private",
    };
    for (error, kind, says) in [
        (
            CacheControlError::Empty,
            "empty",
            "a Cache-Control holds a directive",
        ),
        (
            CacheControlError::Repeated { name: "public" },
            "repeated",
            "a Cache-Control says `public` twice",
        ),
        (
            contradiction,
            "contradiction",
            "a Cache-Control's `public` contradicts its `private`",
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), says);
    }
}
