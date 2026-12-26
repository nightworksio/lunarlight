//! A key pressed and a text composed, as a person's keyboard has a page
//! told of them.
//!
//! An event a script makes moves no focus and presses no button. The
//! browser does both for a key it was itself told of, by
//! `Input.dispatchKeyEvent`, and has the page told of a composition by
//! `Input.imeSetComposition`, so a page is tried by these as by a hand.

use lunarlight_json::New;

use super::command;
use crate::frame::Frame;

/// The keys that write no character, or one that has a name, each with the
/// number Windows has for it, which the browser acts by.
pub const KEYS: [(&str, u32); 14] = [
    ("Backspace", 8),
    ("Tab", 9),
    ("Enter", 13),
    ("Escape", 27),
    ("Space", 32),
    ("PageUp", 33),
    ("PageDown", 34),
    ("End", 35),
    ("Home", 36),
    ("ArrowLeft", 37),
    ("ArrowUp", 38),
    ("ArrowRight", 39),
    ("ArrowDown", 40),
    ("Delete", 46),
];

/// The modifiers a key is held with, each with the bit the protocol has for
/// it.
pub const HELD: [(&str, u32); 4] = [("Alt", 1), ("Control", 2), ("Meta", 4), ("Shift", 8)];

/// The bit of the modifier that writes another character, where the others
/// have a key write none.
const SHIFT: u32 = 8;

/// A key, and the modifiers it is pressed with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keystroke {
    key: String,
    code: String,
    number: u32,
    /// What it writes, where it writes anything.
    text: Option<String>,
    held: u32,
}

impl Keystroke {
    /// The key `written` names, after the modifiers it is held with, each
    /// with a `+` behind it: `j`, `Enter`, `Shift+Tab`, `Control+s`. Nothing
    /// where it names none.
    ///
    /// A key is one of [`KEYS`], or the one character it writes. Shift makes
    /// a letter a capital, and any other character is named as it is
    /// written, `!` and not `Shift+1`, since which key writes it is the
    /// keyboard's to say. A `+` is not named.
    ///
    /// ```
    /// use lunarlight_browser::cdp::Keystroke;
    ///
    /// assert!(Keystroke::read("Shift+Tab").is_some());
    /// assert!(Keystroke::read("Hyper+k").is_none());
    /// ```
    #[must_use]
    pub fn read(written: &str) -> Option<Self> {
        let (held, key) = match written.rsplit_once('+') {
            Some((held, key)) => (bits(held)?, key),
            None => (0, written),
        };
        let mut stroke = named(key).or_else(|| character(key, held))?;
        stroke.held = held;
        // With any other modifier a key is a command and writes nothing.
        stroke.text = stroke.text.filter(|_| matches!(held, 0 | SHIFT));
        Some(stroke)
    }

    /// The command `id` that says the key went down, or came up.
    fn told(&self, id: u64, session: Option<&str>, down: bool) -> Frame {
        let (held, number) = (self.held.to_string(), self.number.to_string());
        let text = self.text.as_deref().filter(|_| down);
        // A key that writes is `keyDown`, which the browser follows with
        // the character, and one that does not is `rawKeyDown`.
        let kind = match (down, text) {
            (false, _) => "keyUp",
            (true, None) => "rawKeyDown",
            (true, Some(_)) => "keyDown",
        };
        let mut params = vec![
            ("type", New::String(kind)),
            ("modifiers", New::Number(&held)),
            ("key", New::String(&self.key)),
            ("code", New::String(&self.code)),
            ("windowsVirtualKeyCode", New::Number(&number)),
        ];
        params.extend(text.map(|text| ("text", New::String(text))));
        command(id, session, "Input.dispatchKeyEvent", New::Object(params))
    }
}

/// The bits of the modifiers `written` names, with a `+` between two.
fn bits(written: &str) -> Option<u32> {
    written.split('+').try_fold(0, |all, name| {
        let (_, bit) = HELD.iter().find(|(held, _)| *held == name)?;
        Some(all | bit)
    })
}

/// The key of [`KEYS`] called `name`.
fn named(name: &str) -> Option<Keystroke> {
    let (code, number) = KEYS.iter().find(|(key, _)| *key == name)?;
    let text = match *code {
        "Enter" => Some("\r"),
        "Space" => Some(" "),
        _ => None,
    };
    Some(Keystroke {
        key: if *code == "Space" { " " } else { *code }.to_owned(),
        code: (*code).to_owned(),
        number: *number,
        text: text.map(str::to_owned),
        held: 0,
    })
}

/// The key that writes the one character `text` is. Only a letter and a
/// digit are on a key every keyboard has them on.
fn character(text: &str, held: u32) -> Option<Keystroke> {
    let mut all = text.chars();
    let one = all.next().filter(|one| !one.is_control())?;
    if all.next().is_some() {
        return None;
    }
    let capital = one.to_ascii_uppercase();
    let code = match one {
        'a'..='z' | 'A'..='Z' => format!("Key{capital}"),
        '0'..='9' => format!("Digit{one}"),
        _ => String::new(),
    };
    let key = if held & SHIFT == 0 { one } else { capital }.to_string();
    Some(Keystroke {
        number: if code.is_empty() { 0 } else { capital.into() },
        code,
        text: Some(key.clone()),
        key,
        held,
    })
}

/// The two commands that press `stroke` and let go of it, `id` and the one
/// after it, in the tab attached as `session`. What the page did at the key
/// is done once the first is answered.
///
/// ```
/// use lunarlight_browser::cdp::{Keystroke, press};
///
/// let tab = Keystroke::read("Tab").ok_or("no such key")?;
/// let [down, up] = press(7, None, &tab);
/// assert!(down.as_str().starts_with(r#"{"id":7,"method":"Input.dispatchKeyEvent""#));
/// assert!(up.as_str().contains(r#""type":"keyUp""#));
/// # Ok::<(), &str>(())
/// ```
#[must_use]
pub fn press(id: u64, session: Option<&str>, stroke: &Keystroke) -> [Frame; 2] {
    [
        stroke.told(id, session, true),
        stroke.told(id.saturating_add(1), session, false),
    ]
}

/// The command that has an input method hold `text` where the focus is,
/// written and not settled, with the caret at its end. Every key is part of
/// the composition until [`insert`] ends it, or a `text` of nothing.
#[must_use]
pub fn compose(id: u64, session: Option<&str>, text: &str) -> Frame {
    // The protocol counts as JavaScript does.
    let end = text.encode_utf16().count().to_string();
    let params = New::Object(vec![
        ("text", New::String(text)),
        ("selectionStart", New::Number(&end)),
        ("selectionEnd", New::Number(&end)),
    ]);
    command(id, session, "Input.imeSetComposition", params)
}

/// The command that writes `text` where the focus is, in the place of what
/// is composed there.
#[must_use]
pub fn insert(id: u64, session: Option<&str>, text: &str) -> Frame {
    let params = New::Object(vec![("text", New::String(text))]);
    command(id, session, "Input.insertText", params)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `written` is read as: its key, its code, its number, what it
    /// writes and what it is held with.
    fn read(written: &str) -> Option<(String, String, u32, Option<String>, u32)> {
        let stroke = Keystroke::read(written)?;
        let Keystroke {
            key,
            code,
            number,
            text,
            held,
        } = stroke;
        Some((key, code, number, text, held))
    }

    /// What a key is, as [`read`] tells it.
    fn known(
        key: &str,
        code: &str,
        number: u32,
        text: Option<&str>,
        held: u32,
    ) -> (String, String, u32, Option<String>, u32) {
        let text = text.map(str::to_owned);
        (key.to_owned(), code.to_owned(), number, text, held)
    }

    #[test]
    fn a_key_is_read_with_what_it_writes() {
        for (written, expected) in [
            ("Tab", known("Tab", "Tab", 9, None, 0)),
            ("Enter", known("Enter", "Enter", 13, Some("\r"), 0)),
            ("Space", known(" ", "Space", 32, Some(" "), 0)),
            ("j", known("j", "KeyJ", 74, Some("j"), 0)),
            ("J", known("J", "KeyJ", 74, Some("J"), 0)),
            ("Shift+j", known("J", "KeyJ", 74, Some("J"), 8)),
            ("7", known("7", "Digit7", 55, Some("7"), 0)),
            ("?", known("?", "", 0, Some("?"), 0)),
            ("é", known("é", "", 0, Some("é"), 0)),
            ("Shift+Tab", known("Tab", "Tab", 9, None, 8)),
            ("Control+s", known("s", "KeyS", 83, None, 2)),
            ("Alt+Enter", known("Enter", "Enter", 13, None, 1)),
            ("Meta+Shift+s", known("S", "KeyS", 83, None, 12)),
            ("Shift+Shift+a", known("A", "KeyA", 65, Some("A"), 8)),
            ("Shift+é", known("é", "", 0, Some("é"), 8)),
        ] {
            assert_eq!(read(written), Some(expected), "{written}");
        }
        for written in ["", "+", "Shift+", "+a", "Hyper+a", "ab", "tab", "\n"] {
            assert_eq!(read(written), None, "{written:?}");
        }
    }

    #[test]
    fn a_key_goes_down_and_comes_up() {
        let text = |written: &str| {
            let stroke = Keystroke::read(written).unwrap();
            press(4, Some("S1"), &stroke).map(Frame::into_string)
        };
        assert_eq!(
            text("Shift+a"),
            [
                concat!(
                    r#"{"id":4,"method":"Input.dispatchKeyEvent","params":{"type":"keyDown","#,
                    r#""modifiers":8,"key":"A","code":"KeyA","windowsVirtualKeyCode":65,"#,
                    r#""text":"A"},"sessionId":"S1"}"#
                ),
                concat!(
                    r#"{"id":5,"method":"Input.dispatchKeyEvent","params":{"type":"keyUp","#,
                    r#""modifiers":8,"key":"A","code":"KeyA","windowsVirtualKeyCode":65},"#,
                    r#""sessionId":"S1"}"#
                ),
            ]
        );
        let [down, up] = text("ArrowDown");
        assert!(down.contains(r#""type":"rawKeyDown""#), "{down}");
        assert!(!down.contains(r#""text""#), "{down}");
        assert!(up.contains(r#""type":"keyUp""#), "{up}");
    }

    #[test]
    fn a_text_is_composed_with_its_caret_at_its_end_and_then_written() {
        assert_eq!(
            compose(1, None, "に😀").as_str(),
            concat!(
                r#"{"id":1,"method":"Input.imeSetComposition","params":"#,
                r#"{"text":"に😀","selectionStart":3,"selectionEnd":3}}"#
            )
        );
        assert_eq!(
            insert(2, Some("S1"), "日本").as_str(),
            r#"{"id":2,"method":"Input.insertText","params":{"text":"日本"},"sessionId":"S1"}"#
        );
    }
}
