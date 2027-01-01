use super::*;

fn ascii(domain: &str) -> Result<String, Error> {
    to_ascii(domain, Options::new())
}

#[test]
fn a_name_is_mapped_normalised_and_written_in_ascii() {
    assert_eq!(ascii("example.com").as_deref(), Ok("example.com"));
    assert_eq!(ascii("EXAMPLE.com").as_deref(), Ok("example.com"));
    assert_eq!(
        ascii("B\u{fc}cher.example").as_deref(),
        Ok("xn--bcher-kva.example")
    );
    assert_eq!(
        ascii("Bu\u{308}cher.example").as_deref(),
        Ok("xn--bcher-kva.example")
    );
    // Fullwidth letters and an ideographic full stop are mapped; a soft
    // hyphen is dropped.
    assert_eq!(
        ascii("\u{ff27}\u{ff4f}\u{3002}com").as_deref(),
        Ok("go.com")
    );
    assert_eq!(ascii("ex\u{ad}ample").as_deref(), Ok("example"));
    // Jamo are put together into the syllable they write.
    assert_eq!(ascii("\u{1100}\u{1161}").as_deref(), Ok("xn--o39a"));
    assert_eq!(ascii("").as_deref(), Ok(""));
    assert_eq!(ascii("a..b.").as_deref(), Ok("a..b."));
}

#[test]
fn an_a_label_is_read_and_written_again() {
    assert_eq!(
        ascii("xn--bcher-kva.example").as_deref(),
        Ok("xn--bcher-kva.example")
    );
    assert_eq!(
        ascii("XN--BCHER-KVA.example").as_deref(),
        Ok("xn--bcher-kva.example")
    );
    assert_eq!(
        to_unicode("xn--bcher-kva.example", Options::new()).as_deref(),
        Ok("b\u{fc}cher.example")
    );
    for refused in [
        "xn--",
        "xn--abc-",
        "xn--ab\u{fc}",
        "xn--zz-",
        "xn--99999999999",
    ] {
        assert_eq!(ascii(refused), Err(Error::Punycode), "{refused}");
    }
    // What an A-label writes is checked as any label is: `xn--a` writes
    // U+0080, a control.
    assert_eq!(ascii("xn--a"), Err(Error::Disallowed));
    assert_eq!(ascii("xn--1ug.example"), Err(Error::Joiner));
    assert_eq!(ascii("xn--xn--a-fsa"), Err(Error::Hyphen));
    assert_eq!(ascii("xn--a-wbb"), Err(Error::Mark));
}

#[test]
fn ss_and_final_sigma_are_kept_unless_processing_is_transitional() {
    let transitional = Options::new().with_transitional_processing(true);
    assert_eq!(ascii("fa\u{df}.de").as_deref(), Ok("xn--fa-hia.de"));
    assert_eq!(
        to_ascii("fa\u{df}.de", transitional).as_deref(),
        Ok("fass.de")
    );
    // The capital is written as the small letter is, whichever that is.
    let capital = "FA\u{1e9e}.de";
    assert_eq!(to_ascii(capital, transitional).as_deref(), Ok("fass.de"));
    assert_eq!(
        to_ascii(capital, Options::new()).as_deref(),
        Ok("xn--fa-hia.de")
    );
    assert_eq!(to_ascii("a\u{200c}b", transitional).as_deref(), Ok("ab"));
    // An A-label is read as it was registered, whatever the processing.
    assert_eq!(
        to_ascii("xn--fa-hia.de", transitional).as_deref(),
        Ok("xn--fa-hia.de")
    );
}

#[test]
fn each_rule_a_label_breaks_is_named() {
    assert_eq!(ascii("a\u{fffd}"), Err(Error::Disallowed));
    assert_eq!(ascii("\u{301}a"), Err(Error::Mark));
    assert_eq!(ascii("xn--a-ccb.example"), Err(Error::Normalization));
    assert_eq!(ascii("a\u{200d}b"), Err(Error::Joiner));
    assert_eq!(ascii("\u{5d0}.1a"), Err(Error::Bidi));
    assert_eq!(ascii("a.xn--4db.1a"), Err(Error::Bidi));
    // A decoded label is held to the characters a label may hold.
    assert_eq!(ascii("xn--a-yoc"), Err(Error::Bidi));
    assert_eq!(ascii("xn--zn7c.com"), Err(Error::Disallowed));
    let long = "\u{e9}".repeat(MOST_LABEL_CHARACTERS.saturating_add(1));
    assert_eq!(ascii(&long), Err(Error::TooLong));
    assert!(ascii(&"\u{e9}".repeat(MOST_LABEL_CHARACTERS)).is_ok());
    let encoded = format!("xn--{}", "a".repeat(MOST_LABEL_CHARACTERS));
    assert!(matches!(
        ascii(&encoded),
        Err(Error::TooLong | Error::Punycode)
    ));
}

#[test]
fn each_option_turns_its_check_on_and_off() {
    let options = Options::new();
    assert!(!options.check_hyphens() && options.check_bidi() && options.check_joiners());
    assert!(!options.use_std3_ascii_rules() && !options.transitional_processing());
    assert!(!options.verify_dns_length());
    assert_eq!(Options::default(), options);
    // An option turned on that is on stays on.
    assert_eq!(options.with_check_bidi(true), options);
    assert!(
        options
            .with_check_bidi(false)
            .with_check_bidi(true)
            .check_bidi()
    );
    let strict = Options::strict();
    assert!(strict.check_hyphens() && strict.use_std3_ascii_rules() && strict.verify_dns_length());

    assert_eq!(ascii("-a-").as_deref(), Ok("-a-"));
    assert_eq!(to_ascii("-a", strict), Err(Error::Hyphen));
    assert_eq!(to_ascii("a-", strict), Err(Error::Hyphen));
    assert_eq!(to_ascii("ab--c", strict), Err(Error::Hyphen));
    assert_eq!(to_ascii("ab-cd", strict).as_deref(), Ok("ab-cd"));
    assert_eq!(to_ascii("abc-d", strict).as_deref(), Ok("abc-d"));
    assert_eq!(ascii("a_b").as_deref(), Ok("a_b"));
    assert_eq!(to_ascii("a_b", strict), Err(Error::Std3));
    assert_eq!(
        to_ascii("a\u{200d}b", options.with_check_joiners(false)).as_deref(),
        Ok("xn--ab-m1t")
    );
    assert_eq!(
        to_ascii("\u{5d0}.1a", options.with_check_bidi(false)).as_deref(),
        Ok("xn--4db.1a")
    );
    assert_eq!(to_ascii(&"a".repeat(64), strict), Err(Error::Length));
    assert_eq!(to_ascii("a..b", strict), Err(Error::Length));
    assert_eq!(to_ascii("", strict), Err(Error::Length));
    assert_eq!(ascii("example.com.").as_deref(), Ok("example.com."));
    assert_eq!(to_ascii("example.com.", strict), Err(Error::Length));
    let name = [
        "a".repeat(63),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(61),
    ]
    .join(".");
    assert_eq!(to_ascii(&name, strict).as_deref(), Ok(name.as_str()));
    assert_eq!(to_ascii(&format!("{name}e"), strict), Err(Error::Length));
    assert_eq!(
        to_ascii(
            "a",
            options
                .with_check_hyphens(true)
                .with_use_std3_ascii_rules(true)
                .with_verify_dns_length(true)
        ),
        to_ascii("a", strict)
    );
}

#[test]
fn every_error_has_a_kind_and_a_sentence_of_its_own() {
    let mut said = std::collections::BTreeSet::new();
    for (error, kind) in [
        (Error::Disallowed, "disallowed"),
        (Error::Punycode, "punycode"),
        (Error::Hyphen, "hyphen"),
        (Error::Mark, "mark"),
        (Error::Normalization, "normalization"),
        (Error::Joiner, "joiner"),
        (Error::Bidi, "bidi"),
        (Error::Std3, "std3"),
        (Error::Length, "length"),
        (Error::TooLong, "too_long"),
    ] {
        assert_eq!(error.kind(), kind);
        assert!(
            said.insert(error.to_string()),
            "{error:?} says what another says"
        );
    }
    assert_eq!(said.len(), 10);
}

#[test]
fn each_refusal_says_its_id_and_a_sentence_of_its_own() {
    let mut said = Vec::new();
    for error in [
        Error::Disallowed,
        Error::Punycode,
        Error::Hyphen,
        Error::Mark,
        Error::Normalization,
        Error::Joiner,
        Error::Bidi,
        Error::Std3,
        Error::Length,
        Error::TooLong,
    ] {
        let id = format!("idna.name.{}", error.kind());
        assert_eq!(lunarlight_said::Says::said(&error).id(), id);
        assert!(!said.contains(&error.to_string()), "{error}");
        said.push(error.to_string());
    }
}

#[test]
fn the_ace_characters_spell_the_ace() {
    assert!(ACE_CHARACTERS.iter().copied().eq(ACE.chars()));
}
