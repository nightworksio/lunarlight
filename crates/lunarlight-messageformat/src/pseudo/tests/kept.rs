//! A text written around the ranges it keeps, and where in a message what it
//! says at once is.

use std::ops::Range;

use super::*;
use crate::pseudo::{kept_in, within};

/// The ranges `text` has each of `kept` at, in their order.
fn ranges(text: &str, kept: &[&str]) -> Vec<Range<usize>> {
    let mut at = 0;
    let found = kept.iter().map(|kept| {
        let mut found = text.match_indices(kept).map(|(start, _)| start);
        let start = found.find(|start| *start >= at).unwrap();
        at = start.checked_add(kept.len()).unwrap();
        start..at
    });
    found.collect()
}

/// The ranges of these places: the first byte, and the one after the last.
fn placed(places: &[(usize, usize)]) -> Vec<Range<usize>> {
    places.iter().map(|&(start, end)| start..end).collect()
}

#[test]
fn a_text_is_written_around_what_it_keeps() {
    let expanded = Pseudo::preset(PseudoPreset::Expanded);
    let cases: [(&str, &[&str], &str); 9] = [
        ("", &[], "[]"),
        ("Hello {{name}}!", &["{{name}}"], "[Ĥéļļö {{name}}!~~~]"),
        ("%1$s of %2$s", &["%1$s", "%2$s"], "[%1$s öƒ~ %2$s]"),
        ("{{a}}", &["{{a}}"], "[{{a}}]"),
        ("@:a.b c", &["@:a.b"], "[@:a.b ç~]"),
        // Two ranges that touch, and one without a byte.
        ("{{a}}{{b}} c", &["{{a}}", "{{b}}", ""], "[{{a}}{{b}} ç~]"),
        // The text is the caller's whole, with the white space it ends in.
        (" a ", &[], "[ á~ ]"),
        // Nothing that is not kept is read as a placeholder of any syntax.
        ("{a} | :b", &[], "[{á} | :ƀ~~~]"),
        ("é {{я}} é", &["{{я}}"], "[é {{я}} é~]"),
    ];
    for (text, kept, expected) in cases {
        let written = expanded.keeping(text, &ranges(text, kept));
        assert_eq!(written.as_deref(), Ok(expected), "{text}");
    }
    for text in ["", "a {{b}}|c <b>"] {
        assert_eq!(plain().keeping(text, &[]).as_deref(), Ok(text));
    }
}

#[test]
fn a_tag_around_what_is_kept_is_kept_too() {
    let accented = Pseudo::preset(PseudoPreset::Accented);
    let cases: [(&str, &[&str], &str); 6] = [
        ("<b>a</b>", &[], "<b>á</b>"),
        (
            "Go <a href=\"{{u}}\" id=b>on</a>",
            &["{{u}}"],
            "Ĝö <a href=\"{{u}}\" id=b>öñ</a>",
        ),
        // A `>` that is kept ends no tag, and a `<` begins none.
        ("<a {{>}} b> c", &["{{>}}"], "<a {{>}} b> ç"),
        ("{{<}}a> c", &["{{<}}"], "{{<}}á> ç"),
        ("<%s> a <b", &["%s"], "<%s> á <ƀ"),
        // A range that holds a part of a tag, and one that holds it all.
        ("<b id=x>c", &["b id"], "<b id=ẋ>ç"),
    ];
    for (text, kept, expected) in cases {
        let written = accented.keeping(text, &ranges(text, kept));
        assert_eq!(written.as_deref(), Ok(expected), "{text}");
    }
    let whole = accented.keeping("a<b>c", &placed(&[(1, 4)]));
    assert_eq!(whole.as_deref(), Ok("á<b>ç"));
}

#[test]
fn a_range_to_keep_is_in_its_place() {
    let refused = |text: &str, keep: &[(usize, usize)]| {
        let written = plain().keeping(text, &placed(keep));
        assert_eq!(written, Err(PseudoError::KeepOutOfPlace), "{keep:?}");
    };
    let within = |text: &str, keep: &[(usize, usize)]| {
        assert_eq!(
            plain().keeping(text, &placed(keep)).as_deref(),
            Ok(text),
            "{keep:?}"
        );
    };
    within("abc", &[(0, 3)]);
    within("abc", &[(3, 3)]);
    within("abc", &[(0, 1), (1, 1), (1, 2)]);
    refused("abc", &[(3, 4)]);
    refused("abc", &[(4, 4)]);
    refused("abc", &[(0, usize::MAX)]);
    refused("abc", &[(2, 1)]);
    refused("abc", &[(0, 2), (1, 3)]);
    refused("abc", &[(2, 2), (1, 3)]);
    refused("abc", &[(1, 2), (0, 1)]);
    // `é` is two bytes.
    within("éa", &[(0, 2)]);
    refused("éa", &[(0, 1)]);
    refused("éa", &[(1, 2)]);
    refused("éa", &[(1, 1)]);
}

#[test]
fn a_message_is_written_around_what_it_keeps_within_its_texts() {
    let expanded = Pseudo::preset(PseudoPreset::Expanded);
    let cases: [(&str, Syntax, &[&str], &str); 6] = [
        (
            "Hi &amp; {name}",
            Syntax::One,
            &["&amp;"],
            "[Ĥí~ &amp; {name}]",
        ),
        (
            "Hi &amp; {$name}",
            Syntax::Two,
            &["&amp;"],
            "[Ĥí~ &amp; {$name}]",
        ),
        // What is kept is written with the escapes of its syntax.
        ("a '{b}' c", Syntax::One, &["'{b}'"], "[á '{'b'}' ç~]"),
        ("a \\{x\\} b", Syntax::Two, &["\\{x\\}"], "[á \\{x\\} ƀ~]"),
        // A range may reach over an argument, which is written as it is.
        ("a {n} b", Syntax::One, &["a {n} b"], "[a {n} b]"),
        ("a {n} b", Syntax::One, &[], "[á~ {n} ƀ~]"),
    ];
    for (text, syntax, kept, expected) in cases {
        let written = expanded.write_keeping(text, syntax, &ranges(text, kept));
        assert_eq!(written.as_deref(), Ok(expected), "{text}");
        assert!(Message::parse(expected, syntax).is_ok(), "{expected}");
    }
    let each = ".input {$n :number} .match $n one {{a &x; b}} * {{&x; c}}";
    let keep = placed(&[(38, 41), (50, 53)]);
    assert_eq!(
        expanded.write_keeping(each, Syntax::Two, &keep).as_deref(),
        Ok(".input {$n :number} .match $n one {{[á &x; ƀ~]}} * {{[&x; ç~]}}")
    );
    assert_eq!(
        expanded.write("Hi {name}", Syntax::One),
        expanded.write_keeping("Hi {name}", Syntax::One, &[])
    );
}

/// A message, the ranges it keeps, and what it is written as.
type Case = (&'static str, &'static [(usize, usize)], &'static str);

#[test]
fn a_plain_message_of_laravel_is_written_around_what_it_keeps() {
    let expanded = Pseudo::preset(PseudoPreset::Expanded);
    let cases: [Case; 4] = [
        ("Hi %s, :name", &[(3, 5)], "[Ĥí %s,~~ :name]"),
        (
            "{0} None|[1,*] %d items",
            &[(15, 17)],
            "{0} [Ñöñé~~]|[1,*] [%d íţéɱš~~]",
        ),
        // A range may reach over a `|` and a condition.
        (
            "{0} None|[1,*] Some",
            &[(7, 10)],
            "{0} [Ñöñ~~e]|[1,*] [Šöɱé~~]",
        ),
        (" a ", &[(0, 3)], " [a] "),
    ];
    for (text, keep, expected) in cases {
        let written = expanded.laravel_keeping(text, &placed(keep));
        assert_eq!(written.as_deref(), Ok(expected), "{text}");
    }
    assert_eq!(
        expanded.laravel("Hi :name"),
        expanded.laravel_keeping("Hi :name", &[])
    );
}

#[test]
fn a_range_a_message_keeps_is_in_its_place_once_it_is_read() {
    for keep in [&[(2, 3)][..], &[(1, 1), (0, 1)], &[(0, 1), (0, 1)]] {
        let written = plain().write_keeping("a", Syntax::One, &placed(keep));
        assert_eq!(written, Err(PseudoError::KeepOutOfPlace), "{keep:?}");
        let written = plain().laravel_keeping("a", &placed(keep));
        assert_eq!(written, Err(PseudoError::KeepOutOfPlace), "{keep:?}");
    }
    // `é` is two bytes.
    let within = plain().write_keeping("é", Syntax::Two, &placed(&[(1, 2)]));
    assert_eq!(within, Err(PseudoError::KeepOutOfPlace));
    // A message that cannot be read is refused before its ranges.
    let unread = plain().write_keeping("{", Syntax::One, &placed(&[(5, 6)]));
    assert!(
        matches!(unread, Err(PseudoError::Unreadable(_))),
        "{unread:?}"
    );
    let past = "a".repeat(Message::MOST_BYTES + 1);
    let refused = plain().laravel_keeping(&past, &placed(&[(2, 1)]));
    assert_eq!(refused, Err(PseudoError::PseudoTooLong));
}

#[test]
fn a_text_with_what_it_keeps_is_within_the_longest_that_is_read() {
    let most = Message::MOST_BYTES;
    let whole = "a".repeat(most);
    assert_eq!(plain().keeping(&whole, &[]).as_deref(), Ok(&*whole));
    let accented = Pseudo::preset(PseudoPreset::Accented);
    let kept = accented.keeping(&whole, &placed(&[(0, most)]));
    assert_eq!(kept.as_deref(), Ok(&*whole));
    let refused = accented.keeping(&whole, &placed(&[(1, most)]));
    assert_eq!(refused, Err(PseudoError::PseudoTooLong));
    // Its length is looked at before the ranges.
    let past = "a".repeat(most + 1);
    let refused = plain().keeping(&past, &placed(&[(2, 1)]));
    assert_eq!(refused, Err(PseudoError::PseudoTooLong));
}

#[test]
fn what_a_message_says_at_once_is_where_its_brackets_go() {
    let brackets = Pseudo::preset(PseudoPreset::Bracketed);
    for (syntax, messages) in [(Syntax::One, &ONE[..]), (Syntax::Two, &TWO[..])] {
        for message in messages {
            let mut around = String::new();
            let mut at = 0;
            for said in Message::said_in(message, syntax).unwrap() {
                let (before, said_there) = (&message[at..said.start], &message[said.clone()]);
                write!(around, "{before}[{said_there}]").unwrap();
                at = said.end;
            }
            around.push_str(&message[at..]);
            // Each reads as what the brackets are written around, whatever
            // escapes the writer chooses.
            let written = brackets.write(message, syntax).unwrap();
            assert_eq!(read(&around, syntax), read(&written, syntax), "{message}");
        }
    }
    let said = |text| Message::said_in(text, Syntax::Two).unwrap();
    assert_eq!(said(".local $x = {1} {{}} \n"), placed(&[(18, 18)]));
    assert_eq!(said(""), placed(&[(0, 0)]));
    let unread = Message::said_in("{$a", Syntax::Two).unwrap_err();
    assert_eq!(unread, Message::parse("{$a", Syntax::Two).unwrap_err());
}

#[test]
fn only_what_lies_in_a_part_is_kept_of_it_from_its_start() {
    let keep = [0..2, 3..6, 7..9];
    // A range that ends where the part starts, or starts where it ends,
    // holds nothing of it.
    assert_eq!(within(&keep, 1..7), [0..1, 2..5]);
    assert_eq!(within(&keep, 4..8), [0..2, 3..4]);
    assert_eq!(within(&keep, 9..12), Vec::<Range<usize>>::new());
}

#[test]
fn a_character_the_source_does_not_write_ends_what_is_kept() {
    // `\{` writes `{`; past what is written, nothing is kept.
    let kept = kept_in("a{b", "a\\{", &[0..1, 2..3]);
    assert_eq!(kept, [0..1, 1..2]);
}
