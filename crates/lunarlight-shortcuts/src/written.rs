//! Keys as a platform writes them, and as a screen reader says them.

use crate::stroke::{PLACES, PLUS, is_single, is_symbol};
use crate::{Key, Keys, Modifier, Platform, Stroke};

/// The name of a word, how an Apple keyboard shows it, how any other does,
/// and the word in English.
type Word = (&'static str, &'static str, &'static str, &'static str);

/// Each key and modifier that is not shown by its own character, each
/// punctuation mark, which a screen reader may pass over in silence, and
/// the word between two strokes.
pub(crate) const WORDS: [Word; 52] = [
    ("Control", "⌃", "Ctrl", "Control"),
    ("Option", "⌥", "Alt", "Option"),
    ("Alt", "⌥", "Alt", "Alt"),
    ("Shift", "⇧", "Shift", "Shift"),
    ("Command", "⌘", "⌘", "Command"),
    ("Meta", "⌘", "Meta", "Meta"),
    ("then", "then", "then", "then"),
    ("ArrowDown", "↓", "↓", "Down Arrow"),
    ("ArrowLeft", "←", "←", "Left Arrow"),
    ("ArrowRight", "→", "→", "Right Arrow"),
    ("ArrowUp", "↑", "↑", "Up Arrow"),
    ("Backspace", "⌫", "Backspace", "Backspace"),
    ("Delete", "⌦", "Del", "Delete"),
    ("End", "↘", "End", "End"),
    ("Enter", "↩", "Enter", "Enter"),
    ("Escape", "⎋", "Esc", "Escape"),
    ("Home", "↖", "Home", "Home"),
    ("PageDown", "⇟", "PgDn", "Page Down"),
    ("PageUp", "⇞", "PgUp", "Page Up"),
    ("Space", "Space", "Space", "Space"),
    ("!", "!", "!", "Exclamation Mark"),
    ("\"", "\"", "\"", "Quotation Mark"),
    ("#", "#", "#", "Number Sign"),
    ("$", "$", "$", "Dollar Sign"),
    ("%", "%", "%", "Percent Sign"),
    ("&", "&", "&", "Ampersand"),
    ("'", "'", "'", "Apostrophe"),
    ("(", "(", "(", "Left Parenthesis"),
    (")", ")", ")", "Right Parenthesis"),
    ("*", "*", "*", "Asterisk"),
    ("+", "+", "+", "Plus"),
    (",", ",", ",", "Comma"),
    ("-", "-", "-", "Minus"),
    (".", ".", ".", "Period"),
    ("/", "/", "/", "Slash"),
    (":", ":", ":", "Colon"),
    (";", ";", ";", "Semicolon"),
    ("<", "<", "<", "Less Than"),
    ("=", "=", "=", "Equals"),
    (">", ">", ">", "Greater Than"),
    ("?", "?", "?", "Question Mark"),
    ("@", "@", "@", "At Sign"),
    ("[", "[", "[", "Left Bracket"),
    ("\\", "\\", "\\", "Backslash"),
    ("]", "]", "]", "Right Bracket"),
    ("^", "^", "^", "Caret"),
    ("_", "_", "_", "Underscore"),
    ("`", "`", "`", "Backquote"),
    ("{", "{", "{", "Left Brace"),
    ("|", "|", "|", "Vertical Bar"),
    ("}", "}", "}", "Right Brace"),
    ("~", "~", "~", "Tilde"),
];

/// The order modifiers are shown and said in: Apple's own, which is the
/// usual one of the others too.
pub(crate) const ORDER: [Modifier; 4] = [
    Modifier::Control,
    Modifier::Alt,
    Modifier::Shift,
    Modifier::Meta,
];

/// The word named `name`, where there is one.
fn word(name: &str) -> Option<&'static Word> {
    WORDS.iter().find(|word| word.0 == name)
}

/// What `name` is called in English: `Question Mark` for `?`, `Up Arrow`
/// for `ArrowUp`, and the name itself for what is said as it is written.
///
/// It is what an application whose pages are in English hands to
/// [`written`]. One in another language hands its own words, by the same
/// names.
#[must_use]
pub fn english(name: &str) -> String {
    word(name).map_or(name, |word| word.3).to_owned()
}

/// What the modifier `held` is called on `platform`.
const fn called(held: Modifier, platform: Platform) -> &'static str {
    match (held, platform) {
        (Modifier::Alt, Platform::Apple) => "Option",
        (Modifier::Meta, Platform::Apple) => "Command",
        (other, _) => other.name(),
    }
}

/// The key `usual` as it is printed on a keyboard: a letter large. `ß` in
/// capitals is two letters, and its key shows the one.
fn large(usual: String) -> String {
    let large = usual.to_uppercase();
    if is_single(&usual) && is_single(&large) {
        large
    } else {
        usual
    }
}

/// The names of `stroke`'s modifiers and of its key on `platform`, in the
/// order they are shown: a letter as the key shows it, large.
fn names(stroke: &Stroke, platform: Platform) -> Vec<String> {
    let held = stroke.held(platform);
    let mut names: Vec<String> = ORDER
        .into_iter()
        .filter(|modifier| held.contains(modifier))
        .map(|modifier| called(modifier, platform).to_owned())
        .collect();
    names.push(large(stroke.key().usual()));
    names
}

/// `stroke` as `platform` shows it: Apple's symbols side by side, and the
/// names of any other joined by `+`.
fn shown(stroke: &Stroke, platform: Platform) -> String {
    let apple = platform == Platform::Apple;
    let shown: Vec<String> = names(stroke, platform)
        .into_iter()
        .map(|name| {
            word(&name).map_or_else(
                || name.clone(),
                |word| (if apple { word.1 } else { word.2 }).to_owned(),
            )
        })
        .collect();
    shown.join(if apple { "" } else { "+" })
}

/// `stroke` as `aria-keyshortcuts` writes it on `platform`, where it can.
///
/// ARIA asks for the keys that are pressed and not for what they write, so
/// a symbol that a keyboard may write with Shift or `AltGr`, such as `?`,
/// has none: which keys those are is not known. The number pad's `+` is
/// named, since that sign joins the keys.
fn aria(stroke: &Stroke, platform: Platform) -> Option<String> {
    let usual = stroke.key().usual();
    let printed = PLACES.iter().any(|(_, key)| *key == usual)
        || usual.chars().all(|one| one.is_ascii_digit());
    if matches!(stroke.key(), Key::Written(_)) && is_symbol(&usual) && !printed {
        return None;
    }
    let held = stroke.held(platform);
    let mut parts: Vec<String> = ORDER
        .into_iter()
        .filter(|modifier| held.contains(modifier))
        .map(|modifier| modifier.name().to_owned())
        .collect();
    parts.push(if usual == "+" {
        PLUS.to_owned()
    } else {
        large(usual)
    });
    Some(parts.join("+"))
}

/// Keys written out.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Written {
    /// As the platform shows them: `⇧⌘K`, `Ctrl+Shift+K`, `G H`.
    pub shown: String,
    /// As they are said, for the accessible name of what shows them, since
    /// a screen reader says `⌘` in many ways or not at all: `Shift Command
    /// K`, `G then H`.
    pub spoken: String,
    /// The value of `aria-keyshortcuts`, for the element that does the same
    /// when it is pressed. ARIA has no way to write a sequence, or a symbol
    /// whose keys differ from one keyboard to the next.
    pub aria: Option<String>,
}

/// `keys` as `platform` writes them, each word by `words`: the English ones
/// are [`english`]'s.
///
/// A key known by its place is written as the keyboard of the United States
/// shows it. No browser but Chromium's tells what another keyboard has
/// there.
#[must_use]
pub fn written(keys: &Keys, platform: Platform, words: &dyn Fn(&str) -> String) -> Written {
    let strokes = keys.strokes();
    let show: Vec<String> = strokes
        .iter()
        .map(|stroke| shown(stroke, platform))
        .collect();
    let said: Vec<String> = strokes
        .iter()
        .map(|stroke| {
            let said: Vec<String> = names(stroke, platform)
                .iter()
                .map(|name| words(name))
                .collect();
            said.join(" ")
        })
        .collect();
    let alone = match strokes {
        [stroke] => aria(stroke, platform),
        _ => None,
    };
    Written {
        shown: show.join(" "),
        spoken: said.join(&format!(" {} ", words("then"))),
        aria: alone,
    }
}

/// One shortcut of the list, for a page that shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Help<A, S> {
    /// What it does.
    pub does: A,
    /// What it does, said to a person.
    pub label: String,
    /// The scope it holds in.
    pub scope: S,
    /// Whether it is on.
    pub on: bool,
    /// Its keys, each way there is to press it.
    pub keys: Vec<Written>,
}
