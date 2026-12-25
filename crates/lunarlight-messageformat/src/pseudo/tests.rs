use std::fmt::Write;

use super::{Pseudo, PseudoError, PseudoPreset, accented};
use crate::testing::read;
use crate::{Message, MessageError, Syntax};

/// Options that change no text, so that what is written is the source with
/// the escapes the writer chooses.
fn plain() -> Pseudo {
    Pseudo::new(false, 0, "", "").unwrap()
}

fn lengthened(share: u16) -> Pseudo {
    Pseudo::new(false, share, "", "").unwrap()
}

/// Holds each message to what it is written as, and what is written to
/// being a message.
#[track_caller]
fn all(pseudo: &Pseudo, syntax: Syntax, cases: &[(&str, &str)]) {
    let mut wrong = String::new();
    for (text, expected) in cases {
        let found = pseudo.write(text, syntax);
        if found.as_deref() != Ok(*expected) {
            write!(
                wrong,
                "\n{text}\n  expected {expected}\n  found    {found:?}"
            )
            .unwrap();
        }
        if let Err(errors) = Message::parse(expected, syntax) {
            write!(wrong, "\n{expected}\n  is no message: {errors:?}").unwrap();
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// Messages that hold every way a text is written in MF1.
const ONE: [&str; 20] = [
    "",
    "<b>Bold</b> and <br/> 1 < 2 > 0 <i",
    "Click <a href='{'{url}'}'>here</a>, <{n, plural, other {<u>#</u>}}>",
    "{n, plural, other {<b{g, select, other {x>y}}>#</b>}}",
    "<a{b}<i>{c}>d</a>",
    "It's {a}",
    "It''s '' {a}'s",
    "l'{a}",
    "'{a}' '}b'' c'",
    "'{a}'''' '{a}",
    "'# #",
    "a } b",
    "'",
    "'{",
    "{n, plural, one {# a#} other {'#' {x} '{'#'}'}}",
    "{g, select, a {# ''#''} other {'{#}'}}",
    "{n, plural, other {{g, select, other {# {n, selectordinal, other {'#'#}}}}}}",
    "{n, plural, offset:1 =0 {''} one {'#'''} other {# and #}}",
    "{d, date, yyyy '}' {} 'at' HH}. {0}",
    "Привет, {name} \t\n",
];

/// Messages that hold every way a text is written in MF2.
const TWO: [&str; 15] = [
    "",
    "<b>Bold</b> and <br/> 1 < 2 > 0 <i",
    "Click <a href=|{$url}|>here</a>, {#i}<u>{/i}</u>",
    ".input {$n :number} .match $n one {{<b>one}} * {{</b>{$n}<b}}",
    "Hello {$name}!",
    "a \\{b\\} \\\\ \\| | ' #",
    "{$a}{$b}",
    "  spaced  ",
    "{#b}bold{/b} and {#br/}",
    "{|a {b}| :string} c",
    "{{}}",
    "{{ quoted \\}\\} }} \n",
    ".local $x = {1} {{a {$x} b}}",
    ".input {$n :number} .match $n one {{one}} |{{| {{}} * {{{$n} \\{others\\}}}",
    ".input {$n :number} .input {$g :string} .match $n $g 1 a {{}} * * {{x}}\u{3000}",
];

#[test]
fn options_that_change_nothing_write_the_message_it_was() {
    for (syntax, messages) in [(Syntax::One, &ONE[..]), (Syntax::Two, &TWO[..])] {
        for message in messages {
            let written = plain().write(message, syntax).unwrap();
            assert_eq!(read(&written, syntax), read(message, syntax), "{message}");
            assert_eq!(plain().write(&written, syntax).unwrap(), written);
        }
    }
}

#[test]
fn every_preset_writes_a_message_with_the_same_parts() {
    // A text and a value written in the message are shown in quotes, so
    // what is outside them is every part that is no text.
    let bones = |text: &str, syntax| {
        let shown = read(text, syntax);
        shown.split('"').step_by(2).collect::<String>()
    };
    for (syntax, messages) in [(Syntax::One, &ONE[..]), (Syntax::Two, &TWO[..])] {
        for message in messages.iter().filter(|message| !message.contains('"')) {
            for preset in PseudoPreset::ALL {
                let pseudo = Pseudo::preset(preset);
                let once = pseudo.write(message, syntax).unwrap();
                assert!(Message::parse(&once, syntax).is_ok(), "{once}");
                let twice = pseudo.write(&once, syntax).unwrap();
                assert!(Message::parse(&twice, syntax).is_ok(), "{twice}");
                assert_eq!(bones(&once, syntax), bones(message, syntax), "{once}");
                // The tags in its text are its markup too.
                let source = Message::parse(message, syntax).unwrap();
                for written in [&once, &twice] {
                    let read = Message::parse(written, syntax).unwrap();
                    assert_eq!(read.compare(&source), [], "{written}");
                    assert_eq!(source.compare(&read), [], "{written}");
                }
            }
        }
    }
}

#[test]
fn mf1_quotes_what_would_not_be_text() {
    all(
        &plain(),
        Syntax::One,
        &[
            ("", ""),
            ("It's {a}", "It''s {a}"),
            ("It''s", "It''s"),
            ("'{a}'", "'{'a'}'"),
            ("l'{a}", "l'{'a'}'"),
            ("a } b", "a '}' b"),
            ("a {b} }", "a {b} '}'"),
            ("'{}'", "'{}'"),
            ("'{a}'''' '{a}", "'{'a'}''''' {a}"),
            ("'{'''", "'{'''"),
            ("'''{'", "'''{'"),
            ("'{''}'x", "'{''}'x"),
            ("# '#'", "# ''#''"),
        ],
    );
}

#[test]
fn mf1_quotes_a_hash_where_it_is_the_number() {
    all(
        &plain(),
        Syntax::One,
        &[
            (
                "{n, plural, one {# a#} other {'#' {x}}}",
                "{n, plural, one {# a#} other {'#' {x}}}",
            ),
            (
                "{n, selectordinal, other {a'#'b'#{'}}",
                "{n, selectordinal, other {a'#'b'#{'}}",
            ),
            (
                "{n, plural, offset:1 other {'#'}}",
                "{n, plural, offset:1 other {'#'}}",
            ),
            (
                "{g, select, other {# ''#''}}",
                "{g, select, other {# ''#''}}",
            ),
            (
                "{n, plural, other {{g, select, other {#}}}}",
                "{n, plural, other {{g, select, other {#}}}}",
            ),
            (
                "{g, select, other {{n, plural, other {'#'}}}}",
                "{g, select, other {{n, plural, other {'#'}}}}",
            ),
        ],
    );
}

#[test]
fn mf2_escapes_what_would_not_be_text() {
    all(
        &plain(),
        Syntax::Two,
        &[
            ("", ""),
            ("a \\{b\\} \\\\ \\| | ' #", "a \\{b\\} \\\\ | | ' #"),
            ("\\{\\{x", "\\{\\{x"),
            ("{{a \\{ b}}", "{{a \\{ b}}"),
            ("{|a {b}| :string} c", "{|a {b}| :string} c"),
        ],
    );
}

#[test]
fn letters_are_accented_and_nothing_else_is() {
    for (letters, table) in [('a'..='z', Pseudo::LOWER), ('A'..='Z', Pseudo::UPPER)] {
        assert_eq!(table.chars().count(), 26);
        let written: String = letters.map(accented).collect();
        assert_eq!(written, table);
        assert!(table.chars().all(|letter| !letter.is_ascii()), "{table}");
        // A letter that is written as itself or as another's would be read
        // as one that was never accented, or as the wrong one.
        let again: String = table.chars().map(accented).collect();
        assert_eq!(again, table);
    }
    let both = format!("{}{}", Pseudo::LOWER, Pseudo::UPPER);
    let mut each: Vec<char> = both.chars().collect();
    each.sort_unstable();
    each.dedup();
    assert_eq!(each.len(), 52);
    for other in ['@', '[', '`', '{', '0', ' ', 'é', 'я', '~'] {
        assert_eq!(accented(other), other);
    }
    let accents = Pseudo::preset(PseudoPreset::Accented);
    all(
        &accents,
        Syntax::One,
        &[
            (
                "Hello {name}, it's 5 o'clock",
                "Ĥéļļö {name}, íţ''š 5 ö''çļöçķ",
            ),
            ("ÅÅ é Привет", "ÅÅ é Привет"),
            (
                "{count, plural, one {# file} other {# files}}",
                "{count, plural, one {# ƒíļé} other {# ƒíļéš}}",
            ),
            ("{d, date, yyyy 'at' HH} at", "{d, date, yyyy 'at' HH} áţ"),
        ],
    );
    all(
        &accents,
        Syntax::Two,
        &[
            ("{|a b| :string} c", "{|a b| :string} ç"),
            (
                ".input {$n :number} .match $n one {{One}} * {{Other}}",
                ".input {$n :number} .match $n one {{Öñé}} * {{Öţĥéŕ}}",
            ),
        ],
    );
    all(&plain(), Syntax::One, &[("Hello", "Hello")]);
}

#[test]
fn a_text_is_lengthened_by_its_share_rounded_up() {
    all(
        &lengthened(0),
        Syntax::One,
        &[("abc", "abc"), ("{a}", "{a}")],
    );
    all(
        &lengthened(1),
        Syntax::One,
        &[("a", "a~"), ("", ""), ("{a}", "{a}")],
    );
    all(
        &lengthened(50),
        Syntax::One,
        &[("ab", "ab~"), ("abc", "abc~~"), ("abcd", "abcd~~")],
    );
    all(
        &lengthened(100),
        Syntax::One,
        &[
            ("abc", "abc~~~"),
            // White space is not lengthened for, and the filler is written
            // before the white space a text ends in.
            ("a b", "a b~~"),
            ("ab \t\n\r", "ab~~ \t\n\r"),
            (" \t\n\r", " \t\n\r"),
            (" a", " a~"),
            // Every other character counts, whatever it is.
            ("a\u{a0}", "a\u{a0}~~"),
            ("日本", "日本~~"),
            // Each text by itself, in every variant.
            ("ab {x} c", "ab~~ {x} c~"),
            (
                "{n, plural, one {a} other {bc {x}}}",
                "{n, plural, one {a~} other {bc~~ {x}}}",
            ),
            ("a'{'", "a'{'~~"),
        ],
    );
    all(
        &lengthened(Pseudo::MOST_SHARE),
        Syntax::Two,
        &[("a", "a~~"), ("a\\{ ", "a\\{~~~~ ")],
    );
}

#[test]
fn the_brackets_go_around_all_that_is_said() {
    let brackets = Pseudo::preset(PseudoPreset::Bracketed);
    all(
        &brackets,
        Syntax::One,
        &[
            ("", "[]"),
            ("a", "[a]"),
            ("{a}", "[{a}]"),
            ("{a} b {c}", "[{a} b {c}]"),
            (
                "{n, plural, one {a} other {}}",
                "[{n, plural, one {a} other {}}]",
            ),
        ],
    );
    all(
        &brackets,
        Syntax::Two,
        &[
            ("", "[]"),
            ("a", "[a]"),
            ("  a  ", "[  a  ]"),
            ("{$a}", "[{$a}]"),
            ("{#b}x{/b}", "[{#b}x{/b}]"),
            ("{{}}", "{{[]}}"),
            ("{{}} \n\u{200e}", "{{[]}} \n\u{200e}"),
            ("{{a}}", "{{[a]}}"),
            (
                ".local $x = {1} {{a {$x}}}  ",
                ".local $x = {1} {{[a {$x}]}}  ",
            ),
            (
                ".input {$n :number} .match $n one {{one}} |{{| {{}} * {{{$n}}}",
                ".input {$n :number} .match $n one {{[one]}} |{{| {{[]}} * {{[{$n}]}}",
            ),
        ],
    );
    let wide = Pseudo::new(false, 0, "⟦ ", " ⟧").unwrap();
    all(&wide, Syntax::Two, &[("a", "⟦ a ⟧")]);
    let open = Pseudo::new(false, 0, "(", "").unwrap();
    all(&open, Syntax::One, &[("a", "(a")]);
    let close = Pseudo::new(false, 0, "", ")").unwrap();
    all(&close, Syntax::One, &[("a", "a)")]);
}

#[test]
fn a_preset_is_its_options() {
    let options = |pseudo: &Pseudo| {
        (
            pseudo.accents(),
            pseudo.share(),
            pseudo.open().to_owned(),
            pseudo.close().to_owned(),
        )
    };
    let expected = [
        ("accented", (true, 0, String::new(), String::new())),
        ("bracketed", (false, 0, "[".to_owned(), "]".to_owned())),
        ("expanded", (true, 40, "[".to_owned(), "]".to_owned())),
    ];
    for (preset, (name, held)) in PseudoPreset::ALL.into_iter().zip(expected) {
        assert_eq!(preset.name(), name);
        assert_eq!(PseudoPreset::named(name), Some(preset));
        assert_eq!(options(&Pseudo::preset(preset)), held);
        let (accents, share, open, close) = held;
        let own = Pseudo::new(accents, share, &open, &close).unwrap();
        assert_eq!(own, Pseudo::preset(preset));
    }
    assert_eq!(PseudoPreset::named("Expanded"), None);
    let own = Pseudo::new(true, 7, "(", ")").unwrap();
    assert_eq!(options(&own), (true, 7, "(".to_owned(), ")".to_owned()));
}

#[test]
fn a_preset_written_twice_keeps_its_accents_and_grows_again() {
    let expanded = Pseudo::preset(PseudoPreset::Expanded);
    all(
        &expanded,
        Syntax::One,
        &[
            ("Hello {name}!", "[Ĥéļļö~~ {name}!~]"),
            ("Hi", "[Ĥí~]"),
            ("[Ĥí~]", "[[Ĥí~]~~]"),
            ("Привет {name}", "[Привет~~~ {name}]"),
        ],
    );
    all(
        &expanded,
        Syntax::Two,
        &[("Hello, {$name}!", "[Ĥéļļö,~~~ {$name}!~]")],
    );
    let accents = Pseudo::preset(PseudoPreset::Accented);
    for (syntax, messages) in [(Syntax::One, &ONE[..]), (Syntax::Two, &TWO[..])] {
        for message in messages {
            let once = accents.write(message, syntax).unwrap();
            assert_eq!(accents.write(&once, syntax).unwrap(), once);
        }
    }
}

#[test]
fn a_share_is_within_its_bound() {
    let most = Pseudo::MOST_SHARE;
    assert_eq!(most, 200);
    assert_eq!(Pseudo::new(false, most, "", "").unwrap().share(), most);
    assert_eq!(Pseudo::new(false, most - 1, "", "").unwrap().share(), 199);
    for share in [most + 1, u16::MAX] {
        let refused = Pseudo::new(false, share, "", "").unwrap_err();
        assert_eq!(refused, PseudoError::ShareOutOfBounds);
    }
    // The share is looked at before the brackets.
    let refused = Pseudo::new(false, most + 1, "{", "{").unwrap_err();
    assert_eq!(refused.kind(), "share_out_of_bounds");
}

#[test]
fn a_bracket_is_within_its_bound_and_holds_no_syntax() {
    let most = Pseudo::MOST_BRACKET_BYTES;
    assert_eq!(most, 16);
    let longest = "é".repeat(most / 2);
    let pseudo = Pseudo::new(false, 0, &longest, &longest).unwrap();
    assert_eq!((pseudo.open(), pseudo.close()), (&*longest, &*longest));
    let under = "x".repeat(most - 1);
    assert_eq!(Pseudo::new(false, 0, &under, &under).unwrap().open(), under);
    let over = format!("{longest}x");
    for (open, close) in [(&*over, ""), ("", &*over)] {
        let refused = Pseudo::new(false, 0, open, close).unwrap_err();
        assert_eq!(refused, PseudoError::BracketTooLong);
    }
    let refused = Pseudo::BRACKET_REFUSED.chars();
    for character in refused.chain(['\0', '\u{1f}', '\u{7f}', '\u{80}', '\u{9f}']) {
        let bracket = format!("({character})");
        for (open, close) in [(&*bracket, ""), ("", &*bracket)] {
            let refused = Pseudo::new(false, 0, open, close).unwrap_err();
            assert_eq!(refused, PseudoError::BracketCharacter, "{character:?}");
        }
    }
    assert_eq!(Pseudo::BRACKET_REFUSED, "{}#'\\|.<>");
    for character in [' ', '\u{a0}', '[', '~', '!', '⟦', '"'] {
        let bracket = character.to_string();
        let pseudo = Pseudo::new(false, 0, &bracket, &bracket).unwrap();
        assert_eq!(pseudo.close(), bracket);
    }
    // A bracket is looked at whole before the next, its length first.
    let long = format!("{{{over}");
    assert_eq!(
        Pseudo::new(false, 0, &long, "").unwrap_err().kind(),
        "bracket_too_long"
    );
    assert_eq!(
        Pseudo::new(false, 0, "{", &over).unwrap_err().kind(),
        "bracket_character"
    );
}

#[test]
fn a_message_that_cannot_be_read_is_refused_with_its_errors() {
    let pseudo = Pseudo::preset(PseudoPreset::Expanded);
    for (text, syntax) in [
        ("{a {b} c} {} {d", Syntax::One),
        ("{a, plural, one {}}", Syntax::One),
        ("{$a", Syntax::Two),
        (".match $n * {{}}", Syntax::Two),
    ] {
        let errors = Message::parse(text, syntax).unwrap_err();
        let refused = pseudo.write(text, syntax).unwrap_err();
        assert_eq!(refused.kind(), errors[0].kind());
        assert_eq!(refused.to_string(), errors[0].to_string());
        assert_eq!(refused.errors(), errors);
        assert_eq!(refused, PseudoError::Unreadable(errors));
    }
    let long = " ".repeat(Message::MOST_BYTES + 1);
    let refused = plain().write(&long, Syntax::One).unwrap_err();
    assert_eq!(refused.kind(), "too_long");
    assert_eq!(refused.errors()[0].span(), 0..long.len());
}

#[test]
fn what_would_be_written_too_long_is_refused() {
    let most = Message::MOST_BYTES;
    let accents = Pseudo::preset(PseudoPreset::Accented);
    // An accented letter is two bytes.
    for syntax in [Syntax::One, Syntax::Two] {
        let written = accents.write(&"a".repeat(most / 2), syntax).unwrap();
        assert_eq!(written.len(), most);
        let refused = accents.write(&"a".repeat(most / 2 + 1), syntax);
        assert_eq!(refused, Err(PseudoError::PseudoTooLong));
    }
    let brackets = Pseudo::preset(PseudoPreset::Bracketed);
    let written = brackets.write(&"a".repeat(most - 2), Syntax::One).unwrap();
    assert_eq!(written.len(), most);
    let refused = brackets.write(&"a".repeat(most - 1), Syntax::One);
    assert_eq!(refused, Err(PseudoError::PseudoTooLong));
    let longer = lengthened(Pseudo::MOST_SHARE);
    let refused = longer.write(&"a".repeat(most / 2), Syntax::Two);
    assert_eq!(refused, Err(PseudoError::PseudoTooLong));
}

#[test]
fn an_error_says_what_is_wrong() {
    let said = [
        (
            PseudoError::ShareOutOfBounds,
            "share_out_of_bounds",
            "the text is lengthened by 200 in 100 at most",
        ),
        (
            PseudoError::BracketTooLong,
            "bracket_too_long",
            "a bracket is 16 bytes at most",
        ),
        (
            PseudoError::BracketCharacter,
            "bracket_character",
            "a bracket holds no control character and none of {}#'\\|.<>",
        ),
        (
            PseudoError::PseudoTooLong,
            "pseudo_too_long",
            "the pseudo-localised message is longer than 65536 bytes",
        ),
        (
            PseudoError::Unreadable(Vec::new()),
            "syntax_error",
            "the message cannot be read",
        ),
    ];
    for (error, kind, words) in said {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), words);
        assert_eq!(error.errors(), [] as [MessageError; 0]);
    }
}

#[test]
fn a_tag_in_a_text_is_written_as_it_is() {
    let accented = Pseudo::preset(PseudoPreset::Accented);
    all(
        &accented,
        Syntax::Two,
        &[
            ("<b>Bold</b> text", "<b>Ɓöļð</b> ţéẋţ"),
            ("a<br>b<br/>c<hr />d", "á<br>ƀ<br/>ç<hr />ð"),
            ("<my-tag x='a > b'>c", "<my-tag x='a > ƀ'>ç"),
            ("<a\thref=x>b", "<a\thref=x>ƀ"),
            ("<A1>b</A1>", "<A1>ƀ</A1>"),
            ("<a><b>c", "<a><b>ç"),
            ("<a<b>c", "<a<b>ç"),
            ("x<a>", "ẋ<a>"),
        ],
    );
    // A tag is one from its `<` to its `>`, through the values within it.
    all(
        &accented,
        Syntax::One,
        &[
            (
                "Click <a href=\"{url}\" title=\"{t}\">here</a> now",
                "Çļíçķ <a href=\"{url}\" title=\"{t}\">ĥéŕé</a> ñöŵ",
            ),
            ("<a {b} c {d}> e", "<a {b} c {d}> é"),
            ("a <b {c} d", "á <ƀ {c} ð"),
        ],
    );
}

#[test]
fn what_is_no_tag_is_text_like_any_other() {
    let accented = Pseudo::preset(PseudoPreset::Accented);
    all(
        &accented,
        Syntax::Two,
        &[
            ("a <b c", "á <ƀ ç"),
            ("a < b > c", "á < ƀ > ç"),
            ("<1a>b", "<1á>ƀ"),
            ("<-a>b", "<-á>ƀ"),
            ("</>a<>b< a>", "</>á<>ƀ< á>"),
            ("a>b<", "á>ƀ<"),
            ("<é>a", "<é>á"),
        ],
    );
    // A tag ends in the pattern it starts in, and a variant has its own.
    all(
        &accented,
        Syntax::One,
        &[
            (
                "<b{n, plural, other {x>y<i>z}}>w",
                "<b{n, plural, other {ẋ>ý<i>ž}}>ŵ",
            ),
            (
                "{n, plural, one {<b} other {c>d}}",
                "{n, plural, one {<ƀ} other {ç>ð}}",
            ),
        ],
    );
    all(
        &accented,
        Syntax::Two,
        &[(
            ".input {$n :number} .match $n one {{<b}} * {{c>d}}",
            ".input {$n :number} .match $n one {{<ƀ}} * {{ç>ð}}",
        )],
    );
}

#[test]
fn a_tag_is_not_lengthened_and_the_filler_is_outside_it() {
    all(
        &lengthened(100),
        Syntax::Two,
        &[
            ("Bold</b>", "Bold~~~~</b>"),
            ("<b>Bold", "<b>Bold~~~~"),
            ("<br>", "<br>"),
            ("a<br> <br> ", "a~<br> <br> "),
            ("<b> a </b> ", "<b> a~ </b> "),
            ("a <b", "a <b~~~"),
        ],
    );
    all(
        &lengthened(50),
        Syntax::One,
        &[
            (
                "Go <a href=\"{url}\">on</a>",
                "Go~ <a href=\"{url}\">on~</a>",
            ),
            ("<a {b}>", "<a {b}>"),
            ("<a {b} c", "<a~ {b} c~"),
        ],
    );
    let expanded = Pseudo::preset(PseudoPreset::Expanded);
    all(
        &expanded,
        Syntax::One,
        &[
            (
                "Click <a href=\"{url}\">here</a> now",
                "[Çļíçķ~~ <a href=\"{url}\">ĥéŕé</a> ñöŵ~~~]",
            ),
            ("<b>Hi</b>", "[<b>Ĥí~</b>]"),
            ("[<b>Ĥí~</b>]", "[[<b>Ĥí~</b>]~~]"),
        ],
    );
}

#[test]
fn a_bracket_writes_no_tag() {
    for (open, close) in [("<", ""), ("", ">"), ("a<", ""), ("", "b>")] {
        let refused = Pseudo::new(false, 0, open, close).unwrap_err();
        assert_eq!(refused, PseudoError::BracketCharacter, "{open}{close}");
    }
    // What a text ends in starts no tag with a bracket after it.
    let lettered = Pseudo::new(false, 0, "", "b").unwrap();
    let written = lettered.write("a <", Syntax::Two).unwrap();
    assert_eq!(written, "a <b");
    let source = Message::parse("a <", Syntax::Two).unwrap();
    let read = Message::parse(&written, Syntax::Two).unwrap();
    assert_eq!(read.compare(&source), []);
}
