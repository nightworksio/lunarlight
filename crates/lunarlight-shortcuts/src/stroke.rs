//! The keys of a shortcut: a stroke, and a sequence of them.

use std::collections::BTreeSet;
use std::fmt;

use crate::{Error, Kind, Platform};

/// The most strokes of a sequence. A longer one is remembered by nobody,
/// and each stroke it waits for is one more key that seems to do nothing.
pub const MOST_STROKES: usize = 4;

/// A key held while another is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Modifier {
    /// The platform's own modifier: Command on an Apple keyboard, Control
    /// on any other.
    Primary,
    /// Control, on every keyboard.
    Control,
    /// Alt, which an Apple keyboard calls Option.
    Alt,
    /// Shift.
    Shift,
    /// Command on an Apple keyboard, and the Windows key on another, whose
    /// strokes the system keeps.
    Meta,
}

impl Modifier {
    /// Every modifier, in the order a stroke writes them.
    pub const ALL: [Self; 5] = [
        Self::Primary,
        Self::Control,
        Self::Alt,
        Self::Shift,
        Self::Meta,
    ];

    /// The modifier's name: the one the UI Events specification gives its
    /// key, and `Primary`, which is this crate's own.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Primary => "Primary",
            Self::Control => "Control",
            Self::Alt => "Alt",
            Self::Shift => "Shift",
            Self::Meta => "Meta",
        }
    }
}

lunarlight_named::named!(Modifier);

/// The key a stroke presses, and what it is known by.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    /// What it writes, or is named: `s`, `?`, `Enter`, `ArrowUp`, the
    /// values of `KeyboardEvent.key`, and `Space` for the space bar. For a
    /// key that stands for a word: it is found by what is printed on it,
    /// wherever a keyboard has it.
    Written(String),
    /// Where it is: `KeyW`, `Digit1`, `Slash`, the values of
    /// `KeyboardEvent.code`, each named by what it writes on the keyboard
    /// of the United States. For keys chosen by where the fingers are, and
    /// for a keyboard that writes another script.
    Placed(String),
}

/// How the text of a key known by its place begins.
pub(crate) const AT: &str = "at:";
/// The key `+`, whose own character is what joins a stroke's keys.
pub(crate) const PLUS: &str = "Plus";
/// The space bar, whose own character is what parts a sequence's strokes.
pub(crate) const SPACE: &str = "Space";

/// The keys, by either name, that no shortcut is matched by: a modifier or
/// a lock by itself, a key that writes nothing yet, and one a keyboard has
/// no name for.
pub(crate) const UNUSABLE: [&str; 28] = [
    "Alt",
    "AltGraph",
    "AltLeft",
    "AltRight",
    "CapsLock",
    "Compose",
    "Control",
    "ControlLeft",
    "ControlRight",
    "Dead",
    "Fn",
    "FnLock",
    "Hyper",
    "Meta",
    "MetaLeft",
    "MetaRight",
    "NumLock",
    "OSLeft",
    "OSRight",
    "Process",
    "ScrollLock",
    "Shift",
    "ShiftLeft",
    "ShiftRight",
    "Super",
    "Symbol",
    "SymbolLock",
    "Unidentified",
];

/// What the keys that write punctuation write on the keyboard of the United
/// States, by their place, and the second Enter, which is as the first.
pub(crate) const PLACES: [(&str, &str); 12] = [
    ("Backquote", "`"),
    ("Backslash", "\\"),
    ("BracketLeft", "["),
    ("BracketRight", "]"),
    ("Comma", ","),
    ("Equal", "="),
    ("Minus", "-"),
    ("NumpadEnter", "Enter"),
    ("Period", "."),
    ("Quote", "'"),
    ("Semicolon", ";"),
    ("Slash", "/"),
];

/// What the keys beside those write: the number pad's signs, whose digits
/// are named as the others are, and the keys the keyboard of the United
/// States has not, by what a keyboard that has them prints there. A person
/// writes each by one press, so it is a character as a letter is.
pub(crate) const BESIDE: [(&str, &str); 10] = [
    ("IntlBackslash", "\\"),
    ("IntlRo", "\\"),
    ("IntlYen", "¥"),
    ("NumpadAdd", "+"),
    ("NumpadComma", ","),
    ("NumpadDecimal", "."),
    ("NumpadDivide", "/"),
    ("NumpadEqual", "="),
    ("NumpadMultiply", "*"),
    ("NumpadSubtract", "-"),
];

/// Whether `text` is one character.
pub(crate) fn is_single(text: &str) -> bool {
    text.chars().count() == 1
}

/// The one character `text` in lower case. `İ` is two there, an `i` and its
/// dot, and the key that writes it is the `i`'s.
fn small(text: &str) -> String {
    text.to_lowercase().chars().take(1).collect()
}

/// Whether `text` is one character without a case of its own: a digit, a
/// punctuation mark, a symbol, a letter of a script with one case.
pub(crate) fn is_symbol(text: &str) -> bool {
    is_single(text) && text.to_lowercase() == text.to_uppercase()
}

/// The key a press names `key`, as a stroke names it: a letter in lower
/// case, whether Shift or a lock wrote it large, and the space bar by name.
pub(crate) fn settled(key: &str) -> String {
    match key {
        " " => SPACE.to_owned(),
        _ if is_single(key) => small(key),
        _ => key.to_owned(),
    }
}

impl Key {
    /// The key as strokes compare it, or a refusal of what is none.
    fn checked(self) -> Result<Self, Error> {
        let named = |name: &str| {
            name.starts_with(|first: char| first.is_ascii_uppercase())
                && name.chars().all(|one| one.is_ascii_alphanumeric())
                && !UNUSABLE.contains(&name)
        };
        match self {
            Self::Written(key) if is_single(&key) => {
                if key == " " || key.chars().any(char::is_control) {
                    Err(Error::new(Kind::Key))
                } else {
                    Ok(Self::Written(small(&key)))
                }
            }
            Self::Written(name) if named(&name) => Ok(Self::Written(name)),
            Self::Placed(name) if !is_single(&name) && named(&name) => Ok(Self::Placed(name)),
            _ => Err(Error::new(Kind::Key)),
        }
    }

    /// Whether pressing it alone in a text writes there, a character or a
    /// line. Space does too, and is not asked about: with a modifier it is the
    /// system's, and no shortcut's.
    fn writes(&self) -> bool {
        let usual = self.usual();
        is_single(&usual) || usual == "Enter"
    }

    /// What the key writes or is named: its own where it is known by that,
    /// and else what its place writes on the keyboard of the United States,
    /// which most keyboards that write Latin letters are near.
    #[must_use]
    pub fn usual(&self) -> String {
        let code = match self {
            Self::Written(key) => return key.clone(),
            Self::Placed(code) => code,
        };
        let character = code
            .strip_prefix("Key")
            .or_else(|| code.strip_prefix("Digit"))
            .or_else(|| code.strip_prefix("Numpad"))
            .filter(|rest| is_single(rest));
        if let Some(character) = character {
            return character.to_lowercase();
        }
        PLACES
            .iter()
            .chain(&BESIDE)
            .find(|(place, _)| place == code)
            .map_or_else(|| code.clone(), |(_, key)| (*key).to_owned())
    }
}

/// A key and the modifiers held with it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Stroke {
    held: BTreeSet<Modifier>,
    key: Key,
}

impl Stroke {
    /// `key` pressed while each of `held` is down.
    ///
    /// # Errors
    ///
    /// [`Kind::Key`] where `key` is none, or one no shortcut is matched by,
    /// and [`Kind::Shifted`] where Shift is asked for beside a symbol: `?`
    /// is written with Shift on one keyboard and without on another, so
    /// the symbol alone says it.
    pub fn new(held: &[Modifier], key: Key) -> Result<Self, Error> {
        Self::made(held.iter().copied().collect(), key)
    }

    fn made(held: BTreeSet<Modifier>, key: Key) -> Result<Self, Error> {
        let key = key.checked()?;
        let shifted = held.contains(&Modifier::Shift);
        match &key {
            Key::Written(written) if shifted && is_symbol(written) => {
                Err(Error::new(Kind::Shifted))
            }
            _ => Ok(Self { held, key }),
        }
    }

    /// The stroke `text` writes: its modifiers and then its key, joined by
    /// `+`, as in `Primary+Shift+s`. A key known by its place is written
    /// after `at:`, as in `Alt+at:KeyB`, and `+` itself as `Plus`.
    ///
    /// # Errors
    ///
    /// Those of [`new`](Self::new), and [`Kind::Modifier`] where what
    /// stands before the key is no modifier, or is one twice.
    pub fn read(text: &str) -> Result<Self, Error> {
        let (before, key) = text
            .rsplit_once('+')
            .map_or((None, text), |(before, key)| (Some(before), key));
        let mut held = BTreeSet::new();
        for name in before.into_iter().flat_map(|before| before.split('+')) {
            let new = Modifier::named(name).is_some_and(|modifier| held.insert(modifier));
            if !new {
                return Err(Error::new(Kind::Modifier));
            }
        }
        let key = match key.strip_prefix(AT) {
            Some(code) => Key::Placed(code.to_owned()),
            None if key == PLUS => Key::Written("+".to_owned()),
            None => Key::Written(key.to_owned()),
        };
        Self::made(held, key)
    }

    /// Its key.
    #[must_use]
    pub const fn key(&self) -> &Key {
        &self.key
    }

    /// The modifiers held on `platform`, with [`Modifier::Primary`] as the
    /// one it stands for there, in the order they are written.
    #[must_use]
    pub fn held(&self, platform: Platform) -> BTreeSet<Modifier> {
        self.held
            .iter()
            .map(|modifier| match modifier {
                Modifier::Primary => platform.primary(),
                other => *other,
            })
            .collect()
    }

    /// Whether it holds nothing, or Shift alone.
    pub(crate) fn is_bare(&self) -> bool {
        self.held.iter().all(|held| *held == Modifier::Shift)
    }

    /// Whether it is a character by itself, as WCAG 2.1.4 counts one:
    /// Shift beside a letter still writes a letter.
    pub(crate) fn is_character(&self) -> bool {
        let usual = self.key.usual();
        self.is_bare() && (is_single(&usual) || usual == SPACE)
    }

    /// Whether it carries a modifier that keeps it from writing a character
    /// on `platform`. Shift writes one on every keyboard, and Option on an
    /// Apple one with a key that writes, but not with an arrow.
    pub(crate) fn is_modified(&self, platform: Platform) -> bool {
        self.held(platform).iter().any(|held| match held {
            Modifier::Shift => false,
            Modifier::Alt => platform == Platform::Other || !self.key.writes(),
            Modifier::Primary | Modifier::Control | Modifier::Meta => true,
        })
    }

    /// Whether one press may be both it and `other` on `platform`: the same
    /// key, by what its place usually writes, with the same modifiers.
    fn is_as(&self, other: &Self, platform: Platform) -> bool {
        self.key.usual() == other.key.usual() && self.held(platform) == other.held(platform)
    }
}

/// The stroke as [`Stroke::read`] reads it.
impl fmt::Display for Stroke {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for held in &self.held {
            write!(f, "{}+", held.name())?;
        }
        match &self.key {
            Key::Written(key) if key == "+" => f.write_str(PLUS),
            Key::Written(key) => f.write_str(key),
            Key::Placed(code) => write!(f, "{AT}{code}"),
        }
    }
}

/// The keys of a shortcut: one stroke, or a few pressed one after another.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Keys(Vec<Stroke>);

impl Keys {
    /// `strokes`, pressed in their order.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where there are none, and [`Kind::Long`] where there
    /// are more than [`MOST_STROKES`].
    pub fn new(strokes: Vec<Stroke>) -> Result<Self, Error> {
        match strokes.len() {
            0 => Err(Error::new(Kind::Empty)),
            1..=MOST_STROKES => Ok(Self(strokes)),
            _ => Err(Error::new(Kind::Long)),
        }
    }

    /// The keys `text` writes: each stroke as [`Stroke::read`] reads one,
    /// with a space between two: `Primary+k` or `g i`. It is what
    /// [`to_string`](ToString::to_string) writes, so what a person chose is
    /// kept as a text.
    ///
    /// # Errors
    ///
    /// Those of [`new`](Self::new) and of [`Stroke::read`].
    pub fn read(text: &str) -> Result<Self, Error> {
        if text.is_empty() {
            return Err(Error::new(Kind::Empty));
        }
        let strokes: Result<Vec<Stroke>, Error> = text.split(' ').map(Stroke::read).collect();
        Self::new(strokes?)
    }

    /// Its strokes, in their order.
    #[must_use]
    pub fn strokes(&self) -> &[Stroke] {
        &self.0
    }

    /// Whether every stroke is a character by itself.
    pub(crate) fn is_character(&self) -> bool {
        self.0.iter().all(Stroke::is_character)
    }

    /// Whether they and `other` are the same on some platform, or one is
    /// the start of the other, which would keep the longer from being
    /// reached.
    pub(crate) fn clashes(&self, other: &Self) -> bool {
        Platform::ALL.into_iter().any(|platform| {
            self.0
                .iter()
                .zip(&other.0)
                .all(|(ours, theirs)| ours.is_as(theirs, platform))
        })
    }
}

/// The keys as [`Keys::read`] reads them.
impl fmt::Display for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (at, stroke) in self.0.iter().enumerate() {
            let between = if at == 0 { "" } else { " " };
            write!(f, "{between}{stroke}")?;
        }
        Ok(())
    }
}
