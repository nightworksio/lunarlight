use crate::address::{is_email, is_url};
use crate::classes::is_css_classes;
use crate::color::is_color;
use crate::identifier::style;
use crate::mime::{is_mime, quoted};
use crate::number::is_number;
use crate::path::is_path;
use crate::pattern::{pattern, same_letter};
use crate::regex::{
    bounds, depth, is_anchor, is_escape, is_quantifier, is_range, is_regex, signals,
};
use crate::{Kind, MOST_READ, PatternKind, Style, Thresholds, kind};

/// What `text` is by the thresholds a reader starts with.
fn of(text: &str) -> Kind {
    kind(text, &Thresholds::new())
}

/// Each of `texts` that `reader` does not answer `expected` for.
fn others<'a>(reader: fn(&str) -> bool, expected: bool, texts: &[&'a str]) -> Vec<&'a str> {
    texts
        .iter()
        .copied()
        .filter(|text| reader(text) != expected)
        .collect()
}

#[test]
fn each_kind_has_a_name_of_its_own() {
    let names = [
        Kind::Prose,
        Kind::Url,
        Kind::Email,
        Kind::Path,
        Kind::Identifier(Style::Kebab),
        Kind::CssClasses,
        Kind::Number,
        Kind::Color,
        Kind::Pattern(PatternKind::Printf),
        Kind::Mime,
        Kind::Regex,
        Kind::Symbol,
        Kind::Blank,
        Kind::Other,
    ]
    .map(Kind::name);
    assert_eq!(
        names,
        [
            "prose",
            "url",
            "email",
            "path",
            "identifier",
            "css_classes",
            "number",
            "color",
            "pattern",
            "mime",
            "regex",
            "symbol",
            "blank",
            "other"
        ]
    );
    assert_eq!(
        [
            Style::Snake,
            Style::Screaming,
            Style::Kebab,
            Style::Camel,
            Style::Pascal,
            Style::Dotted
        ]
        .map(Style::name),
        ["snake", "screaming", "kebab", "camel", "pascal", "dotted"]
    );
    assert_eq!(
        [PatternKind::Date, PatternKind::Printf].map(PatternKind::name),
        ["date", "printf"]
    );
}

#[test]
fn the_thresholds_a_reader_starts_with_are_the_default() {
    let thresholds = Thresholds::default();
    assert_eq!(thresholds, Thresholds::new());
    assert_eq!(thresholds.least_letters, 2);
    assert_eq!(thresholds.least_words, 1);
    assert!((thresholds.least_letter_share - 0.5).abs() < f64::EPSILON);
}

#[test]
fn the_first_kind_that_fits_is_the_answer() {
    assert_eq!(of(""), Kind::Blank);
    assert_eq!(of(" \t\r\n\u{a0}\u{3000}"), Kind::Blank);
    assert_eq!(of("  Save  "), Kind::Prose);
    assert_eq!(of("\thttps://example.com/a\n"), Kind::Url);
    assert_eq!(of("mailto:someone@example.com"), Kind::Url);
    assert_eq!(of("someone@example.com"), Kind::Email);
    assert_eq!(of("image/logo.png"), Kind::Mime);
    assert_eq!(of("src/logo.png"), Kind::Path);
    assert_eq!(of("/foo/i"), Kind::Path);
    assert_eq!(of("/fo+/i"), Kind::Regex);
    assert_eq!(of("100%"), Kind::Number);
    assert_eq!(of("0xFF"), Kind::Number);
    assert_eq!(of("#ffffff"), Kind::Color);
    assert_eq!(of("#123"), Kind::Color);
    assert_eq!(of("%d"), Kind::Pattern(PatternKind::Printf));
    assert_eq!(of("%d.%m.%Y"), Kind::Pattern(PatternKind::Date));
    assert_eq!(of("^.*$"), Kind::Regex);
    assert_eq!(of(".*"), Kind::Symbol);
    assert_eq!(of("btn-a btn-b"), Kind::CssClasses);
    assert_eq!(of("btn-a"), Kind::Identifier(Style::Kebab));
    assert_eq!(of("hover:underline"), Kind::CssClasses);
    assert_eq!(of("auth.failed"), Kind::Identifier(Style::Dotted));
    assert_eq!(of("\u{200b}"), Kind::Symbol);
    assert_eq!(of("Save"), Kind::Prose);
    assert_eq!(of("x"), Kind::Other);
}

#[test]
fn a_text_that_is_no_token_is_prose_where_it_meets_each_threshold() {
    let with = |least_letters, least_words, least_letter_share| Thresholds {
        least_letters,
        least_words,
        least_letter_share,
    };
    assert_eq!(of("ok"), Kind::Prose);
    assert_eq!(kind("ok", &with(3, 1, 0.5)), Kind::Other);
    assert_eq!(kind("yes", &with(3, 1, 0.5)), Kind::Prose);
    assert_eq!(kind("x", &with(1, 1, 0.5)), Kind::Prose);
    assert_eq!(kind("Save", &with(2, 2, 0.5)), Kind::Other);
    assert_eq!(kind("Save it", &with(2, 2, 0.5)), Kind::Prose);
    // A word holds a letter: the dash between two words is none.
    assert_eq!(kind("Save \u{2014} it", &with(2, 3, 0.5)), Kind::Other);
    assert_eq!(of("ab12"), Kind::Prose);
    assert_eq!(of("ab123"), Kind::Other);
    assert_eq!(kind("abc1", &with(2, 1, 0.75)), Kind::Prose);
    assert_eq!(kind("ab12", &with(2, 1, 0.75)), Kind::Other);
    // White space is left out of the share.
    assert_eq!(kind("a b  c\td", &with(2, 1, 1.0)), Kind::Prose);
    assert_eq!(kind("Hello!", &with(2, 1, 1.0)), Kind::Other);
    assert_eq!(kind("ab123456", &with(2, 1, 0.0)), Kind::Prose);
    assert_eq!(kind("ab123456", &with(2, 1, -1.0)), Kind::Prose);
    assert_eq!(kind("Save", &with(2, 1, f64::NAN)), Kind::Other);
    assert_eq!(kind("1/2", &with(0, 0, 0.0)), Kind::Prose);
    // The thresholds are asked last, so they make prose of no token.
    assert_eq!(kind("#", &with(0, 0, 0.0)), Kind::Symbol);
    assert_eq!(kind("12", &with(0, 0, 0.0)), Kind::Number);
    assert_eq!(kind("", &with(0, 0, 0.0)), Kind::Blank);
}

#[test]
fn prose_is_prose_in_any_script() {
    for text in [
        "Hello, world!",
        "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{43c}\u{438}\u{440}",
        "\u{3053}\u{3093}\u{306b}\u{3061}\u{306f}\u{4e16}\u{754c}",
        "\u{4f60}\u{597d}",
        "\u{645}\u{631}\u{62d}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}",
        "Hello \u{1f389}",
    ] {
        assert_eq!(of(text), Kind::Prose, "{text}");
    }
    for text in ["\u{1f389}", "\u{1f44d}\u{1f3fd}", "\u{2014}", "\u{2713}"] {
        assert_eq!(of(text), Kind::Symbol, "{text}");
    }
}

#[test]
fn only_the_first_bytes_are_read() {
    assert_eq!(MOST_READ, 16_384);
    let ones = "1".repeat(MOST_READ);
    assert_eq!(of(&format!("{ones}abcde")), Kind::Number);
    assert_eq!(of(&format!("{}abcde", &ones[4..])), Kind::Number);
    assert_eq!(of(&format!("{}abcde", &ones[5..])), Kind::Other);
    // A character the bound falls inside of is not read.
    assert_eq!(of(&format!("{}\u{20ac}", &ones[1..])), Kind::Number);
    assert_eq!(of(&format!("{}\u{20ac}", &ones[2..])), Kind::Number);
    assert_eq!(of(&format!("{}\u{20ac}", &ones[3..])), Kind::Other);
    assert_eq!(of(&format!("{}\u{1f389}", &ones[2..])), Kind::Number);
    assert_eq!(of(&format!("{}\u{1f389}", &ones[3..])), Kind::Number);
    assert_eq!(of(&format!("{}\u{1f389}", &ones[4..])), Kind::Other);
    // What is left is trimmed again.
    let spaces = " ".repeat(16_380);
    assert_eq!(of(&format!("Save{spaces}!?!?!?!?!?!?!?!?")), Kind::Prose);
    assert_eq!(
        of(&format!("Save {}!?!?!?!?!?!?!?!?", &spaces[10..])),
        Kind::Other
    );
    assert_eq!(of(&"a".repeat(65_536)), Kind::Prose);
}

#[test]
fn a_url_has_a_scheme_and_slashes_or_a_scheme_without_them() {
    let urls = [
        "https://example.com",
        "HTTPS://EXAMPLE.COM/",
        "a+b-c.d://x",
        "file:///etc/hosts",
        "//x",
        "//[::1]/x",
        "tel:+31201234567",
        "MAILTO:a@b.c",
        "urn:isbn:0451450523",
    ];
    assert_eq!(others(is_url, true, &urls), [""; 0]);
    let none = [
        "example.com",
        "note:this",
        "Note: read this",
        "mailto:",
        "1http://x",
        "+http://x",
        "http://exa mple.com",
        "http://",
        "// x",
        "//",
        "//-x",
        "///x",
        "C:\\x",
        ":",
        // White space is in no URL, though the URL reader takes it in a path.
        "https://example.com/a b",
        // A host that starts as one and is none.
        "//[",
        // The URL reader passes over a control character before a scheme,
        // and holds a scheme to its own characters.
        "\u{1}https://x",
        "a_b://x",
    ];
    assert_eq!(others(is_url, false, &none), [""; 0]);
}

#[test]
fn an_email_address_is_a_dot_atom_and_a_domain_name() {
    let longest = format!("{}@example.com", "a".repeat(64));
    let label = format!("a@{}.com", "b".repeat(63));
    let label_dot = format!("{}.", "b".repeat(63));
    let domain = format!("a@{}{}.com", label_dot.repeat(3), "b".repeat(57));
    let addresses = [
        "someone@example.com",
        "first.last+tag@sub.example.co.uk",
        "a@b.c",
        "!#$%&'*+/=?^_`{|}~-@b.c",
        "a@1.b2",
        "a@b-c.d",
        longest.as_str(),
        label.as_str(),
        domain.as_str(),
    ];
    assert_eq!(others(is_email, true, &addresses), [""; 0]);
    let longer = format!("{}@example.com", "a".repeat(65));
    let long_label = format!("a@{}.com", "b".repeat(64));
    let long_domain = format!("a@{}{}.com", label_dot.repeat(3), "b".repeat(58));
    let none = [
        "example.com",
        "@b.c",
        "a@",
        "a@b",
        "a@b.1",
        "a@.c",
        "a@b.",
        "a@b..c",
        "a@-b.c",
        "a@b-.c",
        "a@b_c.d",
        "a..b@c.d",
        ".a@c.d",
        "a.@c.d",
        "a b@c.d",
        "a@b@c.d",
        "a(b)@c.d",
        longer.as_str(),
        long_label.as_str(),
        long_domain.as_str(),
    ];
    assert_eq!(others(is_email, false, &none), [""; 0]);
}

#[test]
fn a_media_type_is_a_registered_type_a_subtype_and_parameters() {
    let longest = format!("text/{}", "a".repeat(127));
    let types = [
        "text/plain",
        "Text/Plain",
        "application/vnd.api+json",
        "font/woff2",
        "image/*",
        "*/*",
        "text/*; q=0.5",
        "text/plain;a=b;c=d",
        "text/plain ; a=b",
        "text/plain;\ta=b",
        "text/plain; a=\"b c\"",
        "text/plain; a=\"\"",
        "text/plain; a=\"b\\\"c\"",
        "text/plain; a=\"\u{e9}\\\u{e9}\"",
        longest.as_str(),
    ];
    assert_eq!(others(is_mime, true, &types), [""; 0]);
    let longer = format!("text/{}", "a".repeat(128));
    let none = [
        "text",
        "text/",
        "text/-x",
        "text/pl ain",
        "text/plain;",
        "text/plain; a",
        "text/plain; a=",
        "text/plain; =b",
        "text/plain; \"a\"",
        "text/plain; a\"b\"",
        "text/plain; a=\"b",
        "text/plain; a=\"",
        "text/plain; a=\"b\\",
        "text/plain; a=b c",
        "text/plain a=b",
        "text/plain/x",
        "src/main.rs",
        "src/*",
        "*/plain",
        "/plain",
        longer.as_str(),
    ];
    assert_eq!(others(is_mime, false, &none), [""; 0]);
}

#[test]
fn a_path_is_rooted_or_has_an_extension() {
    let longest = format!("a/b.{}", "c".repeat(12));
    let paths = [
        "/a",
        "/a/",
        "/a/b",
        "/a,b=c@d%e~f-g_h.i",
        "/\u{434}\u{43e}\u{43c}/\u{444}.txt",
        "./",
        "./x",
        "../",
        "../x/y",
        "~/",
        "~/x",
        ".\\x",
        "..\\x\\y",
        "~\\x",
        "C:\\",
        "C:/",
        "c:\\a\\b",
        "C:\\a/b",
        "\\\\s",
        "\\\\s\\x\\",
        "a/b.c",
        "a/b/c.d1",
        "a/.b",
        ".a/b.c",
        longest.as_str(),
    ];
    assert_eq!(others(is_path, true, &paths), [""; 0]);
    let longer = format!("a/b.{}", "c".repeat(13));
    let none = [
        "/",
        "//a",
        "/a//b",
        "/a b",
        "/a+b",
        "/a\\b",
        ".",
        "..",
        "~",
        "./x\\y",
        "./a b",
        "C:",
        "C:x",
        "1:\\x",
        "C:\\a\\\\b",
        "C:\\a b",
        "\\\\",
        "\\\\\\s",
        "\\s",
        "a",
        "a.b",
        "a/b",
        "a/b.",
        "a/b.1",
        "a/b.c-d",
        "a/b.c/",
        "a//b.c",
        "a\\b.c",
        "a/b c.d",
        "a/b\\c.d",
        "ab/c",
        longer.as_str(),
    ];
    assert_eq!(others(is_path, false, &none), [""; 0]);
}

#[test]
fn a_number_is_digits_with_a_sign_and_a_unit() {
    let numbers = [
        "0",
        "007",
        "-7",
        "+3.5",
        "\u{2212}5",
        ".5",
        ",5",
        "-.5",
        "1,234.56",
        "1.234,56",
        "1.2.3",
        "50%",
        "1 %",
        "5\u{2030}",
        "1\u{b0}",
        "1 \u{b0}",
        "1\u{b0}C",
        "1kg",
        "1 kg",
        "1\u{a0}kg",
        "1\u{202f}kg",
        "1 kilo",
        "1 m/s",
        "1 kilo/hour",
        "1\u{b5}m",
        "1e10",
        "1E10",
        "-1.5e-3",
        "6.02e+23",
        "1e3 kg",
        "2e",
        "0xFF",
        "0Xff",
        "-0x1f",
        "0b1010",
        "0B1",
        "0o755",
        "0O7",
    ];
    assert_eq!(others(is_number, true, &numbers), [""; 0]);
    let none = [
        "+",
        "-",
        ".",
        "-.",
        "..5",
        "1.",
        "1,",
        "1..2",
        "1.,2",
        "--1",
        "1  %",
        "1%%",
        "1 kilos",
        "1 m/",
        "1 /s",
        "1 m/s/s",
        "1 m/hours",
        "1\u{b0}/h",
        "1 m\u{b2}",
        "1e+",
        "1e-x",
        "e10",
        "0b2",
        "0o8",
        "0x1g",
        "0x1.5",
        "0b101 kg",
        "1/2",
        "\u{661}\u{662}",
        "a1",
    ];
    assert_eq!(others(is_number, false, &none), [""; 0]);
}

#[test]
fn a_colour_is_a_hash_and_three_four_six_or_eight_hex_digits() {
    let colours = ["#fff", "#FFFA", "#ff8800", "#Ff880080", "#000", "#1234"];
    assert_eq!(others(is_color, true, &colours), [""; 0]);
    let none = [
        "#",
        "#ff",
        "#fffff",
        "#fffffff",
        "#fffffffff",
        "#ggg",
        "fff",
        "##fff",
        "#fff ",
        "#\u{ff10}\u{ff10}\u{ff10}",
    ];
    assert_eq!(others(is_color, false, &none), [""; 0]);
}

#[test]
fn a_printf_pattern_is_directives_and_nothing_a_person_reads() {
    let printf = [
        "%s",
        "%%",
        "%s%",
        "%s %d",
        "%s: %s",
        "%s \u{2013} %s",
        "%1$s",
        "%1$-5d",
        "%-5.2f",
        "%05d",
        "%10.3s",
        "%*d",
        "%.*f",
        "%.f",
        "%+d",
        "% d",
        "%'d",
        "%#x",
        "%hhd",
        "%hd",
        "%lld",
        "%ld",
        "%Lf",
        "%zu",
        "%@",
        "%d",
    ];
    for text in printf {
        assert_eq!(pattern(text), Some(PatternKind::Printf), "{text}");
    }
}

#[test]
fn a_date_pattern_is_directives_and_nothing_a_person_reads() {
    let dates = [
        "%Y",
        "%Y-%m-%d",
        "%H:%M:%S",
        "%Y-%m-%dT%H:%M:%SZ",
        "%-d.%m",
        "%_H",
        "%Ey-%m",
        "%Od.%m",
        "%Y\u{5e74}%m\u{6708}",
        "yyyy-MM",
        "yy-M",
        "yyyyMM",
        "HH:mm:ss.SSS",
        "h:mm a",
        "EEEE, d MMMM y",
        "yy 'on' MM",
        "yy''MM",
        "yy''M",
        "yy '1' MM",
        "yyMM",
        "yyyy\u{5e74}M\u{6708}",
        "Y-m",
        "Y-m-d H:i",
        "D, d M Y",
        "g:i a",
        "d \\d\\e Y",
        "Y\\am",
        "Y\u{5e74}n\u{6708}",
    ];
    for text in dates {
        assert_eq!(pattern(text), Some(PatternKind::Date), "{text}");
    }
}

#[test]
fn a_text_a_person_reads_or_a_directive_cut_short_is_no_pattern() {
    let none = [
        "",
        "%",
        "%5",
        "%-",
        "%1$",
        "%hld",
        "%Q",
        "%5-d",
        "%*5d",
        "%s items",
        "%s \u{4ef6}",
        "%dT%s",
        "%Ey",
        "Hello %s",
        "%Y at %H",
        "%Y %",
        "%Y 1",
        "%Ya",
        "%Y1",
        "yyyy",
        "yy-yy",
        "yyyyM",
        "yMM",
        "yy-MM bb",
        "y-M",
        "yy-MM-1",
        "yy 'on MM",
        "yy-MM '",
        "EEEE, MMMM",
        "hh a",
        "add",
        "my",
        "see me",
        "Y",
        "Y-Y",
        "Ym",
        "a-A",
        "Y-m\\",
        "Y-m-5",
        "Y-b",
        "Y-m b",
        "Y-D",
    ];
    for text in none {
        assert_eq!(pattern(text), None, "{text}");
    }
}

#[test]
fn a_regular_expression_has_delimiters_or_two_constructs() {
    let expressions = [
        "/a+/",
        "/a+/gi",
        "/a b+/",
        "/a/b+/i",
        "^a$",
        "^.*$",
        "\\d\\d",
        "\\d+",
        "\\d{2}",
        "\\d{2,}",
        "\\d{2,3}",
        "\\.\\.",
        "\\/\\/",
        "[a-z]?",
        "[^x]*",
        "[0-9][0-9]",
        "[\\d]+",
        "(a|b)+",
        "(?=a)+",
        "(?:a|b)",
        ".*.*",
        "\\w+@\\w+\\.com",
        "\\e+\\e*",
        // An escape takes one character, of however many bytes.
        "\\\u{e9}+\\\u{e9}*",
        "\\\u{ffff}+\\\u{ffff}*",
        "\\\u{1f389}+\\\u{1f389}*",
        "[\\]a-z]+",
        "a|(b|c)+",
        "((a)|b)+",
        "x)(a|b)+",
    ];
    assert_eq!(others(is_regex, true, &expressions), [""; 0]);
    let none = [
        "",
        "/a/",
        "/a+/q",
        "/+",
        "a b+",
        "^a $",
        "^a",
        "a^b$",
        "a$",
        "a$b",
        "\\d",
        "\\n\\t",
        "\\data\\w",
        "\\d{,2}",
        "\\d{2",
        "\\d{a}",
        "a{2}",
        "a+b*",
        "[a-z]",
        "[abc]+",
        "[-a]+",
        "[a-]+",
        "[a-z",
        "x]+",
        "(a|b)",
        "(a|b|c)",
        "a|b",
        "(a)|b",
        "(?=a)",
        ".+",
        ".+?",
        "...?",
        "{0}",
        "\\d\\",
        // One construct, beside what counts nothing where it stands.
        "^a|b",
        "^a|+",
        "^(a)|b",
        "^a{2}",
        "^{+",
        "^a$b",
        "(ab)+",
        "a+/i",
    ];
    assert_eq!(others(is_regex, false, &none), [""; 0]);
}

#[test]
fn a_quoted_string_runs_to_the_quote_no_backslash_takes() {
    assert_eq!(quoted(b"\""), Some(1));
    assert_eq!(quoted(b"b c\"; d"), Some(4));
    assert_eq!(quoted(b"b\\\"c\""), Some(5));
    assert_eq!(quoted(b"\\\\\""), Some(3));
    assert_eq!(quoted(b""), None);
    assert_eq!(quoted(b"b"), None);
    assert_eq!(quoted(b"b\\"), None);
    assert_eq!(quoted(b"\\\""), None);
}

/// The characters of `text`, as the readers of a regular expression take them.
fn units(text: &str) -> Vec<char> {
    text.chars().collect()
}

#[test]
fn the_constructs_of_a_regular_expression_are_counted_one_by_one() {
    let counts = [
        ("", 0),
        ("a", 0),
        ("^", 1),
        ("$", 1),
        ("^$", 2),
        ("a^", 0),
        ("$a", 0),
        ("\\d", 1),
        ("\\n", 0),
        ("\\+", 1),
        ("\\\\d", 1),
        ("\\d\\d", 2),
        ("\\d+", 2),
        ("\\n+", 1),
        ("\\\u{1f389}+", 1),
        ("+", 0),
        ("a+", 0),
        ("a?", 0),
        (".a", 0),
        (".+", 1),
        (".*", 1),
        (".?", 1),
        (".{2}", 1),
        ("a{2}", 0),
        (".{}", 0),
        ("(a", 0),
        ("(ab)", 0),
        ("(?:a)", 1),
        ("(a)+", 1),
        ("a|b", 0),
        ("(a|b)", 1),
        ("(a|b|c)", 1),
        ("(a)|b", 0),
        ("[a]", 0),
        ("[a-z]", 1),
        ("[^a]", 1),
        ("[a-z]+", 2),
        ("[\\]]+", 2),
    ];
    for (text, count) in counts {
        assert_eq!(signals(text), count, "{text}");
    }
}

#[test]
fn a_backslash_is_a_construct_before_a_meaning_a_slash_or_a_class_that_ends() {
    for text in ["d", "w+", "S ", "d\u{e9}", ".", "/", "\\", "$a"] {
        assert!(is_escape(&units(text), 0), "{text}");
    }
    for text in ["", "n", "e", "da", "d1", "a.", "ad"] {
        assert!(!is_escape(&units(text), 0), "{text}");
    }
    // It is asked of the character at the place named, and of the one
    // after that.
    assert!(is_escape(&['a', 'd'], 1));
    assert!(!is_escape(&['d', 'a'], 1));
    assert!(!is_escape(&['.', 'd', 'a'], 1));
}

#[test]
fn a_hyphen_makes_a_range_between_two_letters_or_digits() {
    assert!(is_range('-', &units("a-z"), 1));
    assert!(is_range('-', &units("0-9"), 1));
    assert!(!is_range('-', &units("a-]"), 1));
    assert!(!is_range('-', &units("[-a"), 1));
    assert!(!is_range('-', &units("a-"), 1));
    assert!(!is_range('-', &units("-a"), 0));
    assert!(!is_range('b', &units("abc"), 1));
}

#[test]
fn an_anchor_is_a_caret_first_or_a_dollar_last() {
    assert!(is_anchor('^', true, false));
    assert!(is_anchor('$', false, true));
    assert!(!is_anchor('^', false, true));
    assert!(!is_anchor('$', true, false));
    assert!(!is_anchor('a', true, true));
}

#[test]
fn a_quantifier_is_a_mark_or_bounds_in_braces() {
    let quantifies = |text: &str| {
        let units = units(text);
        is_quantifier(units.first().copied().unwrap_or_default(), &units, 0)
    };
    for text in ["+", "*", "?", "{2}", "{2,}", "{2,3}", "{12,34}"] {
        assert!(quantifies(text), "{text}");
    }
    for text in [
        "a", ".", "{", "{}", "{,2}", "{2", "{2,", "{a}", "{2,a}", "{2,3", "{2;3}", "a2}",
    ] {
        assert!(!quantifies(text), "{text}");
    }
    // The bounds are read from the character after the brace, wherever it
    // stands.
    assert!(is_quantifier('{', &units("a{2}"), 1));
    assert!(!is_quantifier('{', &units("2{a}"), 1));
    assert!(bounds(&units("a{2,3}"), 2));
    assert!(!bounds(&units("2}{"), 2));
    assert!(!bounds(&units("}"), 0));
    assert!(!bounds(&units("2"), 0));
}

#[test]
fn a_group_opens_and_closes_and_none_closes_that_was_not_opened() {
    assert_eq!(depth(0, '('), 1);
    assert_eq!(depth(2, '('), 3);
    assert_eq!(depth(2, ')'), 1);
    assert_eq!(depth(1, ')'), 0);
    assert_eq!(depth(0, ')'), 0);
    assert_eq!(depth(2, 'a'), 2);
}

#[test]
fn a_run_is_one_letter_repeated_and_any_other_character_alone() {
    assert!(same_letter('y', 'y'));
    assert!(!same_letter('y', 'M'));
    assert!(!same_letter('y', 'Y'));
    assert!(!same_letter('-', '-'));
    assert!(!same_letter('1', '1'));
    assert!(!same_letter('\u{e9}', '\u{e9}'));
    assert!(!same_letter('-', 'y'));
}

#[test]
fn class_names_are_lower_case_words_and_half_of_them_marked() {
    let lists = [
        "a:b",
        "a-b c",
        "a b_c",
        "a-b\tc",
        "a b-c d_e",
        "a b-c d-e f",
        "-a b-c",
        "a1 b-c",
        "w-1/2 x",
        "a-0.5 c",
        "a:b:-c d",
        "a-b  c",
    ];
    assert_eq!(others(is_css_classes, true, &lists), [""; 0]);
    let none = [
        "",
        " ",
        "a",
        "a-b",
        "a b",
        "aBc d-e",
        "a!b c-d",
        "a/b c.d",
        "a b-c d",
        "a b c-d e f",
        "a-b C",
        "a-b c-",
        "a-b /c",
        "- b-c",
        "-1 b-c",
        "1a b-c",
        "a-b c!",
        "a-b \u{e9}",
        "a:",
        ":a",
        "a:1 b-c",
        "a:: b-c",
        "a/b b-c",
        "a.b c-d",
        "a-1/ b-c",
        "see https://example.com",
    ];
    assert_eq!(others(is_css_classes, false, &none), [""; 0]);
}

#[test]
fn an_identifier_is_two_words_joined_in_one_style() {
    let styles = [
        ("a_b", Style::Snake),
        ("_a", Style::Snake),
        ("a_1", Style::Snake),
        ("A_B", Style::Screaming),
        ("A_1", Style::Screaming),
        ("a-b", Style::Kebab),
        ("a-b-1", Style::Kebab),
        ("userId", Style::Camel),
        ("UserId", Style::Pascal),
        ("XMLHttpRequest", Style::Pascal),
        ("a.b", Style::Dotted),
        ("A.b-c.d_e._f", Style::Dotted),
    ];
    for (text, expected) in styles {
        assert_eq!(style(text), Some(expected), "{text}");
    }
    let none = [
        "", "_", "_1", "1a", "1_a", "1-a", "a_B", "a-B", "A-B", "a--b", "a-", "-a", "a_b-c",
        "user", "User", "USER", "a b", "a+b", "a.", ".a", "a..b", "a.1", "a.b c", "\u{e9}_a",
    ];
    for text in none {
        assert_eq!(style(text), None, "{text}");
    }
}
