//! The shared vectors of `vectors/idna/`, run through this crate.
//!
//! They hold what the crate says of a name: whether a label is a U-label,
//! what an A-label and Punycode write, the Bidi rule, how UTS #46 reads a
//! name, and whether a text is a host name as DNS writes it in ASCII, by
//! RFC 1123's grammar and the rules a caller adds. Every implementation
//! answers them, so a name one language takes is a name each takes.
//!
//! # The shapes
//!
//! - `label/…`: `input` is `{ "label" }`. `expect` is `{ "ok": <bool> }`,
//!   whether it is a U-label.
//! - `a-label/…`: `input` is `{ "label" }`. `expect` is `{ "ok": <text> }`,
//!   the U-label the A-label writes, or `null` where it writes none.
//! - `bidi/…`: `input` is `{ "labels" }`, those of one name. `expect` is
//!   `{ "ok": <bool> }`, whether they meet the Bidi rule.
//! - `punycode/encode/…` and `punycode/decode/…`: `input` is `{ "text" }`.
//!   `expect` is `{ "ok": <text> }`, without `xn--` on either side, or
//!   `null` for what is no Punycode.
//! - `to-ascii/…` and `to-unicode/…`: `input` is `{ "name", "options" }`, a
//!   name and the rules it is held to, each by its name in UTS #46 in
//!   `snake_case`: `check_hyphens`, `check_bidi`, `check_joiners`,
//!   `use_std3_ascii_rules`, `transitional_processing` and
//!   `verify_dns_length`. A rule that is not named is off. `expect` is
//!   `{ "ok": <text> }` or `{ "error": <kind> }`, the first rule the name
//!   breaks.
//! - `unicode/read/…`: `input` is `{ "names" }`. `expect` is `{ "ok": [...] }`,
//!   for each name how it is written in Unicode, in ASCII, and in ASCII by
//!   transitional processing, with every other rule on, each `null` where
//!   the name is refused.
//! - `unicode/normalized/…`: `input` is `{ "texts" }`. `expect` is
//!   `{ "ok": [...] }`, each text as `to_unicode` writes it with no rule on,
//!   which is the text in Normalization Form C, since each is of characters
//!   the mapping keeps.
//! - `host/…`: `input` is `{ "text", "rooted", "wildcard" }`: the text, and,
//!   where they are given, whether one dot after the last label is read as
//!   the root's (`false` left out) and whether `*` is taken as the first
//!   label of a longer name (`false` left out). `expect` is `{ "ok": true }`
//!   where the text is a host name, and otherwise
//!   `{ "error": <fault>, "at": <byte> }`: the fault's kind, one of `empty`,
//!   `too_long`, `empty_label`, `label_too_long`, `character`, `hyphen` or
//!   `numeric`, and the byte of the text it is at, the first being 0. A
//!   text longer than any name is refused by its length at byte 253, before
//!   it is read.
//!
//! # Where the cases come from
//!
//! Those below `unicode/` are the tests Unicode publishes, written by
//! `vectors/idna/unicode/convert.py`, which says what it leaves out. Every
//! other was written by hand. Those of a label are from RFC 5891 to 5893 and
//! the registry of RFC 5892's rules, those of Punycode from RFC 3492, whose
//! own samples are among them, and those of `to-ascii/` and `to-unicode/`
//! from UTS #46, sections 4 and 7.
//!
//! Each of a host's name is from RFC 1123 (section 2.1) and RFC 1035
//! (section 2.3.4), which give the grammar and its lengths; the WHATWG URL
//! Standard, whose IPv4 parser says which last labels are numbers; and
//! RFC 6125 (section 6.4.3), which says where a wildcard stands.

#[cfg(test)]
mod runner {
    use lunarlight_idna::host::{Rules, check};
    use lunarlight_idna::{
        Error, Options, a_label, bidi_domain, punycode, to_ascii, to_unicode, u_label,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Host {
        text: String,
        #[serde(default)]
        rooted: bool,
        #[serde(default)]
        wildcard: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Label {
        label: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Labels {
        labels: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Text {
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Name {
        name: String,
        options: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Names {
        names: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Texts {
        texts: Vec<String>,
    }

    /// The input of `case`, in the one shape its kind has.
    fn read<T: for<'de> Deserialize<'de>>(input: Json, case: &str) -> T {
        serde_json::from_value(input).unwrap_or_else(|error| panic!("{case}: {error}"))
    }

    fn chars(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    fn written(characters: Option<Vec<char>>) -> Option<String> {
        characters.map(|characters| characters.iter().collect())
    }

    /// No rule on, and nontransitional.
    fn no_rule() -> Options {
        Options::new()
            .with_check_bidi(false)
            .with_check_joiners(false)
    }

    fn options(named: &[String], case: &str) -> Options {
        named
            .iter()
            .fold(no_rule(), |options, name| match name.as_str() {
                "check_hyphens" => options.with_check_hyphens(true),
                "check_bidi" => options.with_check_bidi(true),
                "check_joiners" => options.with_check_joiners(true),
                "use_std3_ascii_rules" => options.with_use_std3_ascii_rules(true),
                "transitional_processing" => options.with_transitional_processing(true),
                "verify_dns_length" => options.with_verify_dns_length(true),
                _ => panic!("{case}: no such rule as {name}"),
            })
    }

    /// What `read_as` makes of a name held to the rules it says.
    fn named(input: Json, case: &str, read_as: fn(&str, Options) -> Result<String, Error>) -> Json {
        let input: Name = read(input, case);
        match read_as(&input.name, options(&input.options, case)) {
            Ok(name) => json!({ "ok": name }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// Each name as Unicode's own tests ask it, held to every rule.
    fn published(names: &[String]) -> Json {
        let strict = Options::strict();
        let transitional = strict.with_transitional_processing(true);
        names
            .iter()
            .map(|name| {
                json!([
                    to_unicode(name, strict).ok(),
                    to_ascii(name, strict).ok(),
                    to_ascii(name, transitional).ok(),
                ])
            })
            .collect()
    }

    /// Each text normalised, as a name held to no rule is.
    fn normalized(texts: &[String]) -> Json {
        texts
            .iter()
            .map(|text| json!(to_unicode(text, no_rule()).ok()))
            .collect()
    }

    fn host(input: Json, case: &str) -> Json {
        let input: Host = read(input, case);
        let mut rules = Rules::new();
        if input.rooted {
            rules = rules.rooted();
        }
        if input.wildcard {
            rules = rules.wildcard();
        }
        match check(&input.text, rules) {
            Ok(()) => json!({ "ok": true }),
            Err((fault, at)) => json!({ "error": fault.kind(), "at": at }),
        }
    }

    fn answer(case: &str, input: Json) -> Json {
        let mut kind = case.split('/');
        match (kind.next(), kind.next()) {
            (Some("host"), _) => host(input, case),
            (Some("to-ascii"), _) => named(input, case, to_ascii),
            (Some("to-unicode"), _) => named(input, case, to_unicode),
            (first, second) => json!({ "ok": told(first, second, input, case) }),
        }
    }

    /// What is told of a case that no kind of error refuses.
    fn told(first: Option<&str>, second: Option<&str>, input: Json, case: &str) -> Json {
        match (first, second) {
            (Some("label"), _) => json!(u_label(&chars(&read::<Label>(input, case).label))),
            (Some("a-label"), _) => json!(written(a_label(&read::<Label>(input, case).label))),
            (Some("bidi"), _) => {
                let labels = read::<Labels>(input, case).labels;
                let labels: Vec<_> = labels.iter().map(|label| chars(label)).collect();
                json!(bidi_domain(&labels))
            }
            (Some("punycode"), Some("encode")) => {
                json!(punycode::encode(&chars(&read::<Text>(input, case).text)))
            }
            (Some("punycode"), Some("decode")) => {
                json!(written(punycode::decode(&read::<Text>(input, case).text)))
            }
            (Some("unicode"), Some("read")) => published(&read::<Names>(input, case).names),
            (Some("unicode"), Some("normalized")) => normalized(&read::<Texts>(input, case).texts),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/idna"),
            "idna",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
