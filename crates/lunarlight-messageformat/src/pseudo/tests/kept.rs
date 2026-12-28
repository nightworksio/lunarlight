//! A text written around the ranges it keeps, and where in a message what it
//! says at once is.

use std::ops::Range;

use super::*;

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
