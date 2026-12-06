use super::*;

/// The `key=value` words of a line, as they are written.
fn pairs(words: &'static str) -> Vec<(&'static str, &'static str)> {
    words
        .split(' ')
        .map(|word| word.split_once('=').unwrap())
        .collect()
}

fn tables() -> [&'static str; 3] {
    [TAGS, LEGACY, RULES]
}

#[test]
fn both_files_are_of_one_version_of_cldr() {
    assert_eq!(line(LIKELY, "cldr"), "49");
    assert_eq!(line(ALIASES, "cldr"), "49");
    assert_eq!(line(LIKELY, "nothing"), "");
    assert_eq!(line("", "cldr"), "");
    assert_eq!(line("cldr", "cldr"), "");
    assert_eq!(line("cl 4\ncldr 49", "cldr"), "49");
    assert_eq!(line("cldr 49\n", "cldr"), "49");
    assert_eq!(line("cldr 4\u{e9}9", "cldr"), "4\u{e9}9");
    assert_eq!(line("cldr\ncldr 49", "cldr"), "49");
    assert_eq!(split_line(b"ab\ncd\n"), (&b"ab"[..], &b"cd\n"[..]));
    assert_eq!(split_line(b"ab"), (&b"ab"[..], &b""[..]));
    assert_eq!(prefix(b"ab", 1), b"a");
    assert_eq!(prefix(b"ab", 3), b"ab");
}

/// What halving relies on, held over the whole of each table.
#[test]
fn each_table_is_sorted_by_the_bytes_of_its_keys() {
    for table in tables() {
        let keys: Vec<&str> = pairs(table).into_iter().map(|(key, _)| key).collect();
        assert!(keys.len() > 20, "{table}");
        assert!(keys.windows(2).all(|two| two[0] < two[1]), "{table}");
    }
}

#[test]
fn every_key_is_found_and_nothing_between_them() {
    for table in tables() {
        let pairs = pairs(table);
        for (key, value) in &pairs {
            assert_eq!(find(table, key), Some(*value), "{key}");
            assert_eq!(find(table, &format!("{key}0")), None, "{key}0");
            assert_eq!(find(table, &format!("{key}~")), None, "{key}~");
        }
        assert_eq!(find(table, ""), None);
        assert_eq!(find(table, "~"), None);
    }
    assert_eq!(find("", "en"), None);
    assert_eq!(find("en=en-Latn-US", "en"), Some("en-Latn-US"));
}

/// A search halves what is left, so even a key at either end of many words
/// is found in the rounds it has.
#[test]
fn any_word_of_many_is_found_by_halving() {
    let words: Vec<String> = (0..100_000).map(|at| format!("k{at:06}=v{at}")).collect();
    let line = words.join(" ");
    for at in [0, 1, 2, 49_999, 50_000, 99_998, 99_999] {
        assert_eq!(
            find(&line, &format!("k{at:06}")),
            Some(&*format!("v{at}")),
            "{at}"
        );
    }
    assert_eq!(find(&line, "k"), None);
    assert_eq!(find(&line, "k100000"), None);
    assert_eq!(find(&line, "k050000~"), None);
}

/// The readers ask for pairs of subtags and single ones, so a rule with
/// more would never be found.
#[test]
fn no_rule_has_more_than_two_subtags() {
    for (typed, _) in pairs(RULES) {
        let subtags = typed.split('-').filter(|subtag| *subtag != "und").count();
        assert!((1..=2).contains(&subtags), "{typed}");
    }
}

#[test]
fn a_language_of_three_letters_is_found_by_its_bit() {
    assert_eq!(three("aaa"), Some("LatnNG"));
    assert_eq!(three("aaf"), Some("MlymIN"));
    assert_eq!(three("zza"), Some("LatnTR"));
    assert_eq!(three("zzj"), Some("HaniCN"));
    assert_eq!(three("aaq"), Some("LatnUS"));
    assert_eq!(three("abq"), Some("CyrlRU"));
    assert_eq!(three("aaj"), None);
    assert_eq!(three("zzz"), None);
    // A region of three digits makes a word of its own.
    assert_eq!(three("avk"), None);
    for not in ["", "aa", "aaaa", "AAA", "a1a", "a{a", "a`a"] {
        assert_eq!(three(not), None, "{not}");
    }
    let bitmap = BITMAP;
    let set: u32 = bitmap
        .chars()
        .map(|digit| digit.to_digit(16).unwrap().count_ones())
        .sum();
    assert_eq!(set as usize * WIDTH, LANGUAGES.len());
    assert_eq!(bitmap.len() * 4, 26 * 26 * 26);
}

#[test]
fn every_language_of_the_bitmap_is_where_its_bit_says() {
    let mut found = 0;
    for first in b'a'..=b'z' {
        for second in b'a'..=b'z' {
            for third in b'a'..=b'z' {
                let language = String::from_utf8(vec![first, second, third]).unwrap();
                if let Some(likely) = three(&language) {
                    assert_eq!(likely.len(), WIDTH, "{language}");
                    found += 1;
                }
            }
        }
    }
    assert_eq!(found * WIDTH, LANGUAGES.len());
}

#[test]
fn what_is_likely_is_found_in_either_table() {
    let likely = |key| {
        likely(key).map(|found| format!("{}-{}-{}", found.language, found.script, found.region))
    };
    assert_eq!(likely("und").as_deref(), Some("en-Latn-US"));
    assert_eq!(likely("en").as_deref(), Some("en-Latn-US"));
    assert_eq!(likely("zh-TW").as_deref(), Some("zh-Hant-TW"));
    assert_eq!(likely("und-Cyrl").as_deref(), Some("ru-Cyrl-RU"));
    assert_eq!(likely("aaf").as_deref(), Some("aaf-Mlym-IN"));
    assert_eq!(likely("avk").as_deref(), Some("avk-Latn-001"));
    assert_eq!(likely("und-Cpmn").as_deref(), Some("und-Cpmn-CY"));
    assert_eq!(likely("zh-Hans"), None);
    assert_eq!(likely("qaa"), None);
}

#[test]
fn an_alias_is_found_by_its_type() {
    assert_eq!(legacy("i-klingon"), Some("tlh"));
    assert_eq!(legacy("zh-cmn-hans"), Some("zh-Hans"));
    assert_eq!(legacy("art-lojban"), None);
    assert_eq!(rule("iw"), Some("he"));
    assert_eq!(rule("art-lojban"), Some("jbo"));
    assert_eq!(rule("und-hepburn-heploc"), Some("und-alalc97"));
    assert_eq!(rule("und-bu"), Some("und-MM"));
    assert_eq!(
        rule("und-yu"),
        Some("und-RS,und-ME"),
        "a region that was split"
    );
    assert_eq!(rule("no"), None);
    assert_eq!(rule("nb"), None);
}
