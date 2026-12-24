use std::collections::BTreeSet;

use super::*;

/// What a mark is told apart by: its word, its way, whether it is
/// ambiguous, and where it is.
type Found = (&'static str, Address, bool, Range<usize>);

/// No mark.
fn none() -> Vec<Found> {
    Vec::new()
}

fn tag(text: &str) -> Tag {
    text.parse().unwrap()
}

fn words(language: &str) -> AddressWords {
    tag(language).addressing().words().unwrap()
}

fn found(language: &str, text: &str) -> Vec<Found> {
    told(&words(language), text)
}

fn told(words: &AddressWords, text: &str) -> Vec<Found> {
    words
        .marks(text)
        .into_iter()
        .map(|mark| {
            (
                mark.word().as_str(),
                mark.address(),
                mark.is_ambiguous(),
                mark.range(),
            )
        })
        .collect()
}

/// Words of a language that is not there, to hold one rule at a time.
fn made(formal: &'static str, informal: &'static str) -> AddressWords {
    AddressWords {
        lines: [
            (Address::Formal, formal),
            (Address::Formal, ""),
            (Address::Informal, informal),
            (Address::Informal, ""),
        ],
    }
}

/// The texts of the words of one way.
fn texts(words: &AddressWords, address: Address) -> Vec<&'static str> {
    words
        .words()
        .filter(|word| word.address() == address)
        .map(|word| word.as_str())
        .collect()
}

/// Each range of the data, as its first and its last character.
fn ranges() -> Vec<(u32, u32)> {
    RANGES
        .split(' ')
        .map(|range| {
            let (first, last) = range.split_once('-').unwrap();
            (
                u32::from_str_radix(first, 16).unwrap(),
                u32::from_str_radix(last, 16).unwrap(),
            )
        })
        .collect()
}

/// Every language, and language with a region, that has a line of words.
fn keys() -> BTreeSet<&'static str> {
    ADDRESS
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter_map(|(kind, _)| {
            kind.strip_prefix("formal-")
                .or_else(|| kind.strip_prefix("informal-"))
        })
        .collect()
}

#[test]
fn a_way_and_what_is_known_have_the_names_the_vectors_write() {
    assert_eq!(Address::Formal.name(), "formal");
    assert_eq!(Address::Informal.name(), "informal");
    assert_eq!(tag("de").addressing().name(), "words");
    assert_eq!(Addressing::OneWay.name(), "one_way");
    assert_eq!(Addressing::Unknown.name(), "unknown");
    assert_eq!(Addressing::OneWay.words(), None);
    assert_eq!(Addressing::Unknown.words(), None);
}

#[test]
fn a_language_has_words_one_way_or_nothing_known() {
    // Whatever its script, and under a name that is replaced.
    for one_way in ["en", "en-GB", "en-Cyrl", "en-GB-oed"] {
        assert_eq!(tag(one_way).addressing(), Addressing::OneWay, "{one_way}");
    }
    for unknown in [
        "sv",
        "ja",
        "he",
        "iw",
        "und",
        "und-DE",
        "x-ours",
        "i-klingon",
        "zxx",
    ] {
        assert_eq!(tag(unknown).addressing(), Addressing::Unknown, "{unknown}");
    }
    for listed in [
        "cs", "de", "es", "fr", "it", "nl", "pl", "pt", "ro", "ru", "uk",
    ] {
        let words = words(listed);
        assert_ne!(
            texts(&words, Address::Formal),
            Vec::<&str>::new(),
            "{listed}"
        );
        assert_ne!(
            texts(&words, Address::Informal),
            Vec::<&str>::new(),
            "{listed}"
        );
    }
    assert_eq!(keys().len(), 15);
}

#[test]
fn the_words_are_the_canonical_language_s_whatever_else_the_tag_says() {
    let german = tag("de").addressing();
    for same in [
        "DE",
        "de-AT",
        "de-Latn",
        "de-Latn-CH",
        "de-1996",
        "de-u-co-phonebk",
    ] {
        assert_eq!(tag(same).addressing(), german, "{same}");
    }
    assert_eq!(tag("mo").addressing(), tag("ro").addressing());
    assert_eq!(
        texts(&words("nl"), Address::Formal),
        ["u", "uw", "uwe", "uzelf"]
    );
    assert_eq!(
        texts(&words("it"), Address::Informal),
        ["tu", "te", "ti", "tuo", "tua", "tuoi", "tue"]
    );
}

#[test]
fn a_tag_in_another_script_than_its_language_s_is_unknown() {
    assert_eq!(tag("de-Cyrl").addressing(), Addressing::Unknown);
    assert_eq!(tag("ru-Latn").addressing(), Addressing::Unknown);
    assert_eq!(tag("uk-Latn-UA").addressing(), Addressing::Unknown);
    assert_eq!(tag("ru-Cyrl").addressing(), tag("ru").addressing());
    assert_eq!(tag("uk-Cyrl-UA").addressing(), tag("uk").addressing());
}

#[test]
fn a_region_adds_its_words_to_its_language_s() {
    let (bare, brazil, portugal) = (words("pt"), words("pt-BR"), words("pt-PT"));
    assert_eq!(bare, brazil);
    assert_ne!(bare, portugal);
    let formal = texts(&bare, Address::Formal);
    assert!(!formal.contains(&"você"), "{formal:?}");
    let mut with = formal.clone();
    with.push("você");
    assert_eq!(texts(&portugal, Address::Formal), with);
    assert_eq!(
        texts(&portugal, Address::Informal),
        texts(&bare, Address::Informal)
    );

    let mut river = texts(&words("es"), Address::Informal);
    river.push("vos");
    for plate in ["es-AR", "es-PY", "es-UY", "es-Latn-AR"] {
        assert_eq!(texts(&words(plate), Address::Informal), river, "{plate}");
        assert_eq!(
            texts(&words(plate), Address::Formal),
            texts(&words("es"), Address::Formal)
        );
    }
    assert_eq!(words("es-MX"), words("es"));
}

#[test]
fn a_word_is_read_with_its_marks() {
    let read = |written| {
        let word = AddressWord::read(Address::Formal, written);
        (
            word.as_str(),
            word.is_exact(),
            word.is_ambiguous(),
            word.is_ambiguous_at_start(),
        )
    };
    assert_eq!(read("du"), ("du", false, false, false));
    assert_eq!(read("Sie/xs"), ("Sie", true, false, true));
    assert_eq!(read("vous/a"), ("vous", false, true, false));
    assert_eq!(read("вы/xa"), ("вы", true, true, false));
    assert_eq!(read("t'"), ("t'", false, false, false));
    assert_eq!(
        AddressWord::read(Address::Informal, "du").address(),
        Address::Informal
    );
    let sie = words("de").words().next().unwrap();
    assert_eq!((sie.as_str(), sie.address()), ("Sie", Address::Formal));
    assert!(sie.is_exact() && sie.is_ambiguous_at_start() && !sie.is_ambiguous());
}

#[test]
fn a_word_is_found_whole_with_its_way_and_its_place() {
    assert_eq!(
        found("de", "Haben Sie Ihr Konto, hast du deins?"),
        [
            ("Sie", Address::Formal, false, 6..9),
            ("Ihr", Address::Formal, false, 10..13),
            ("du", Address::Informal, false, 26..28),
        ]
    );
    // At the end of the text, and as the whole of it.
    assert_eq!(found("de", "du"), [("du", Address::Informal, false, 0..2)]);
    assert_eq!(found("de", ""), none());
    assert_eq!(found("de", " .,;-"), none());
    // Not at the start, in the middle or at the end of a longer word.
    for longer in [
        "durch",
        "Kakadu",
        "Dual",
        "Industrie",
        "du_",
        "du2",
        "2du",
        "_du",
    ] {
        assert_eq!(found("de", longer), none(), "{longer}");
    }
    assert_eq!(found("nl", "een uur"), none());
    assert_eq!(found("nl", "zou"), none());
    assert_eq!(found("it", "tutto"), none());
}

#[test]
fn an_apostrophe_and_a_hyphen_are_of_no_word() {
    assert_eq!(
        found("de", "Hast du's? Kannst-du"),
        [
            ("du", Address::Informal, false, 5..7),
            ("du", Address::Informal, false, 18..20),
        ]
    );
    assert_eq!(
        found("fr", "Voulez-vous"),
        [("vous", Address::Formal, true, 7..11)]
    );
    // French `t'` is found with its apostrophe, straight or curled, and a
    // `t` without one is not: the `t` of `a-t-il` addresses nobody.
    assert_eq!(
        found("fr", "Je t'aime, t’as vu, a-t-il"),
        [
            ("t'", Address::Informal, false, 3..5),
            ("t’", Address::Informal, false, 11..15),
        ]
    );
    assert_eq!(found("fr", "t"), none());
    assert_eq!(found("fr", "et'"), none());
}

#[test]
fn a_word_is_found_in_any_case_unless_it_is_exact() {
    for written in ["du", "Du", "DU", "dU"] {
        assert_eq!(
            found("de", &format!("und {written}")),
            [("du", Address::Informal, false, 4..6)],
            "{written}"
        );
    }
    // Past ASCII, by the capitals the data holds.
    assert_eq!(
        found("ro", "ȚIE"),
        [("ție", Address::Informal, false, 0..4)]
    );
    assert_eq!(
        found("ru", "и ТЕБЯ, и Твоё"),
        [
            ("тебя", Address::Informal, false, 3..11),
            ("твоё", Address::Informal, false, 16..24),
        ]
    );
    // An exact word is found as it is written and no other way.
    for other in ["und sie", "und SIE", "und sIE", "und ihnen", "und IHNEN"] {
        assert_eq!(found("de", other), none(), "{other}");
    }
    assert_eq!(found("it", "per LA, per LEI"), none());
    assert_eq!(
        found("it", "per La, per Lei"),
        [
            ("La", Address::Formal, true, 4..6),
            ("Lei", Address::Formal, false, 12..15),
        ]
    );
    // The same letters in small ones are another word of the language.
    assert_eq!(
        found("de", "wenn ihr und Ihr"),
        [
            ("ihr", Address::Informal, true, 5..8),
            ("Ihr", Address::Formal, false, 13..16),
        ]
    );
    assert_eq!(
        found("ru", "для вас и для Вас, ВАС"),
        [
            ("вас", Address::Formal, true, 7..13),
            ("Вас", Address::Formal, false, 24..30),
        ]
    );
}

#[test]
fn a_capital_tells_nothing_where_a_sentence_starts() {
    let sie = |text: &str| -> Vec<bool> {
        found("de", text)
            .into_iter()
            .map(|(_, _, ambiguous, _)| ambiguous)
            .collect()
    };
    for starts in [
        "Sie",
        " Sie",
        "„Sie",
        "(Sie",
        "Gut. Sie",
        "Gut! Sie",
        "Gut? Sie",
        "Gut… Sie",
        "Gut: Sie",
        "Gut.\u{a0}»Sie",
        "Gut\nSie",
        "Gut\n\n- Sie",
        "1. Sie",
        "z.B. Sie",
    ] {
        assert_eq!(sie(starts), [true], "{starts:?}");
    }
    for within in [
        "Haben Sie",
        "Gut, Sie",
        "Gut; Sie",
        "Gut - Sie",
        "Gut (Sie",
        "Gut „Sie",
        "Gut\tSie",
        "Gut\rSie",
        "Gut. Haben Sie",
        "a Sie",
        "1 Sie",
    ] {
        assert_eq!(sie(within), [false], "{within:?}");
    }
    assert_eq!(
        sie("Sie haben. Sie! Haben Sie Ihr"),
        [true, true, false, false]
    );
    // A word in any case is as sure where a sentence starts as within one.
    assert_eq!(found("de", "Du"), [("du", Address::Informal, false, 0..2)]);
}

#[test]
fn only_a_word_marked_so_is_ambiguous_and_only_one_marked_so_where_a_sentence_starts() {
    let words = made("Ab/x Cd/xs ef/a", "gh");
    assert_eq!(
        told(&words, "Ab Cd ef gh. Ab Cd ef gh"),
        [
            ("Ab", Address::Formal, false, 0..2),
            ("Cd", Address::Formal, false, 3..5),
            ("ef", Address::Formal, true, 6..8),
            ("gh", Address::Informal, false, 9..11),
            ("Ab", Address::Formal, false, 13..15),
            ("Cd", Address::Formal, false, 16..18),
            ("ef", Address::Formal, true, 19..21),
            ("gh", Address::Informal, false, 22..24),
        ]
    );
    assert_eq!(told(&words, "Cd"), [("Cd", Address::Formal, true, 0..2)]);
    // Nothing is of a language without words, and a word of no characters
    // is found nowhere.
    assert_eq!(told(&made("", ""), "Ab Cd ef gh"), none());
    let nothing = AddressWord::read(Address::Formal, "");
    assert_eq!(nothing.length("du"), None);
    assert_eq!(
        AddressWord::read(Address::Formal, "du").length("du"),
        Some(2)
    );
}

#[test]
fn a_text_is_not_normalized_and_a_mark_is_of_its_word() {
    assert_eq!(found("es", "tú"), [("tú", Address::Informal, false, 0..3)]);
    assert_eq!(found("es", "tu"), [("tu", Address::Informal, false, 0..2)]);
    // Decomposed, it is neither `tú` nor `tu`, and `té` is no `te`.
    assert_eq!(found("es", "tu\u{301}"), none());
    assert_eq!(found("es", "te\u{301}"), none());
    assert_eq!(found("es", "té"), none());
    assert_eq!(found("ru", "твое\u{308}"), none());
    // A soft hyphen keeps a word whole, and a zero width space parts two.
    assert_eq!(found("de", "du\u{ad}rch"), none());
    assert_eq!(
        found("de", "du\u{200b}rch"),
        [("du", Address::Informal, false, 0..2)]
    );
}

#[test]
fn the_marks_are_in_order_apart_and_on_the_boundaries_of_characters() {
    let text = "Вы и ты, «вам» — Твоё… Ваше: тебя!\nВас";
    let marks = words("ru").marks(text);
    assert_eq!(marks.len(), 7);
    let mut end = 0;
    for mark in &marks {
        let range = mark.range();
        assert!(end <= range.start && range.start < range.end, "{range:?}");
        assert!(text.get(range.clone()).is_some(), "{range:?}");
        end = range.end;
    }
    assert_eq!(
        marks
            .iter()
            .map(AddressMark::is_ambiguous)
            .collect::<Vec<_>>(),
        [true, false, true, false, true, false, true]
    );
    // As many marks as words, each found once.
    let many = "du ".repeat(10_000);
    assert_eq!(words("de").marks(&many).len(), 10_000);
}

#[test]
fn a_character_is_of_a_word_as_the_ranges_say() {
    let ranges = ranges();
    assert_eq!(RANGES.len().saturating_add(1) % RANGE, 0);
    assert_eq!(ranges.len(), RANGES.len().saturating_add(1) / RANGE);
    assert!(
        ranges.len() <= STEPS.iter().sum::<usize>(),
        "the steps reach every range"
    );
    assert_eq!(STEPS.map(|step| step.count_ones()), [1; 12]);
    assert!(STEPS.windows(2).all(|pair| pair[0] == pair[1] * 2));
    // In order and apart, as halving them needs.
    assert!(ranges.iter().all(|(first, last)| first <= last));
    assert!(ranges.windows(2).all(|pair| pair[0].1 + 1 < pair[1].0));

    let mut inside = 0_u32;
    let mut held = ranges.iter().copied().peekable();
    for code in 0..=u32::from(char::MAX) {
        while held.next_if(|(_, last)| *last < code).is_some() {}
        let expected = held.peek().is_some_and(|(first, _)| *first <= code);
        inside += u32::from(expected);
        if let Some(character) = char::from_u32(code) {
            assert_eq!(is_word(character), expected, "U+{code:04X}");
        }
    }
    assert!(inside > 140_000, "{inside}");

    for of_word in [
        'a',
        'Z',
        '0',
        '9',
        '_',
        'é',
        'я',
        '\u{301}',
        '\u{ad}',
        '²',
        '\u{e01ef}',
    ] {
        assert!(is_word(of_word), "{of_word:?}");
    }
    for of_none in [
        ' ',
        '\n',
        '\'',
        '’',
        '-',
        '.',
        '/',
        ':',
        '@',
        '[',
        '`',
        '{',
        '«',
        '\u{a0}',
        '\u{200b}',
        '—',
        '\u{e01f0}',
        char::MAX,
    ] {
        assert!(!is_word(of_none), "{of_none:?}");
    }
    assert_eq!(bound(0, 0), Some(0x30));
    assert_eq!(bound(0, LAST), Some(0x39));
    assert_eq!(bound(1, 0), Some(0x41));
    assert_eq!(bound(ranges.len() - 1, LAST), Some(0xe01ef));
    assert_eq!(bound(ranges.len(), 0), None);
    assert_eq!(bound(usize::MAX, usize::MAX), None);
}

#[test]
fn a_capital_has_its_small_letter_where_a_word_has_that_letter() {
    assert_eq!(lower('D'), Some('d'));
    assert_eq!(lower('Ё'), Some('ё'));
    assert_eq!(lower('Ț'), Some('ț'));
    assert_eq!(lower('d'), None);
    assert_eq!(lower(' '), None);
    assert_eq!(lower('='), None);
    // The capital `İ` of Turkish has no small letter of one character.
    assert_eq!(lower('İ'), None);
    let mut capitals = LOWER.split(' ').map(|pair| pair.split_once('=').unwrap().0);
    assert!(
        capitals.clone().is_sorted(),
        "by their bytes, as they are found"
    );
    assert!(capitals.all(|capital| capital.chars().count() == 1));
}

#[test]
fn the_data_is_what_the_readers_rely_on() {
    assert_eq!(ENDS, ".!?…:");
    assert_eq!(ONE_WAY, "en");
    assert_eq!(line(WORD, "unicode"), "16.0.0");
    for key in keys() {
        let words: Vec<AddressWord> = words(key).words().collect();
        assert!(words.len() < 100, "{key}");
        for word in &words {
            let text = word.as_str();
            let mut characters = text.chars();
            let (first, last) = (characters.next().unwrap(), characters.next_back());
            assert!(is_word(first), "{key} {text}");
            assert!(characters.all(is_word), "{key} {text}");
            assert!(last.is_none_or(|last| !ENDS.contains(last)), "{key} {text}");
            // A word found in any case is held in small letters.
            let capital = text.chars().any(|character| lower(character).is_some());
            assert!(word.is_exact() || !capital, "{key} {text}");
            assert!(
                word.is_exact() || !word.is_ambiguous_at_start(),
                "{key} {text}"
            );
            // A word is found as itself, and as nothing else.
            let whole = |other: &&AddressWord| other.length(text).is_some();
            assert_eq!(words.iter().filter(whole).count(), 1, "{key} {text}");
            let stem = text.trim_end_matches(|character| !is_word(character));
            let found: Vec<_> = words
                .iter()
                .filter(|other| other.length(stem) == Some(stem.len()))
                .collect();
            assert!(found.len() <= 1, "{key} {text}");
        }
    }
}
