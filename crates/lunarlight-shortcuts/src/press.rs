//! A press of a key, as a browser tells of one.

use std::collections::BTreeSet;

use crate::field::CHOOSING;
use crate::stroke::{is_symbol, settled};
use crate::{Input, Key, Modifier, Platform, Stroke};

/// What `KeyboardEvent.key` is while an input method has the key.
pub(crate) const COMPOSING: &str = "Process";
/// What `KeyboardEvent.keyCode` is for such a key, in browsers that send a
/// press just before a composition is said to begin, or just after it is
/// said to end.
pub(crate) const COMPOSING_CODE: u32 = 229;

/// The keys that only change what another writes, whose own press is part
/// of a stroke and never one.
pub(crate) const HELD: [&str; 10] = [
    "Alt",
    "AltGraph",
    "CapsLock",
    "Control",
    "Fn",
    "FnLock",
    "Meta",
    "NumLock",
    "ScrollLock",
    "Shift",
];

/// One press of a key: what a `KeyboardEvent` holds that a shortcut is
/// matched by, as plain values.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Press {
    key: String,
    code: String,
    held: BTreeSet<Modifier>,
    alt_graph: bool,
    typing: Option<Input>,
    repeated: bool,
}

impl Press {
    /// The press of the key that writes or is named `key`, at the place
    /// `code`: the event's `key` and `code` as they are.
    #[must_use]
    pub fn new(key: &str, code: &str) -> Self {
        Self {
            key: settled(key),
            code: code.to_owned(),
            held: BTreeSet::new(),
            alt_graph: false,
            typing: None,
            repeated: false,
        }
    }

    /// With `modifier` held as well: the event's `ctrlKey`, `altKey`,
    /// `shiftKey` and `metaKey`. No keyboard has [`Modifier::Primary`], so
    /// a press that is said to hold it matches nothing.
    #[must_use]
    pub fn holding(mut self, modifier: Modifier) -> Self {
        self.held.insert(modifier);
        self
    }

    /// With `AltGr` down, as `getModifierState("AltGraph")` answers. Windows
    /// tells of it as Control and Alt held too. It says nothing on an Apple
    /// keyboard, which has none: Firefox answers so for Option there.
    #[must_use]
    pub const fn alt_graph(mut self, down: bool) -> Self {
        self.alt_graph = down;
        self
    }

    /// Pressed in what takes what is typed, as [`Input::of`] says of the
    /// element that has the focus, or in none.
    #[must_use]
    pub const fn typing(mut self, typing: Option<Input>) -> Self {
        self.typing = typing;
        self
    }

    /// Told of again because the key is still down: the event's `repeat`.
    #[must_use]
    pub const fn repeated(mut self, repeated: bool) -> Self {
        self.repeated = repeated;
        self
    }

    /// Whether an input method has the key: the event's `isComposing`, or
    /// its `keyCode`, 229, which some browsers send alone.
    #[must_use]
    pub fn composing(mut self, composing: bool, key_code: u32) -> Self {
        if composing || key_code == COMPOSING_CODE {
            COMPOSING.clone_into(&mut self.key);
        }
        self
    }

    /// Whether an input method has it.
    pub(crate) fn is_composing(&self) -> bool {
        self.key == COMPOSING
    }

    /// Whether it is of a key that only changes what another writes.
    pub(crate) fn is_held(&self) -> bool {
        HELD.contains(&self.key.as_str())
    }

    /// Whether it goes into what takes what is typed.
    pub(crate) const fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// Whether it is a `<select>`'s own, whatever is held with it.
    pub(crate) fn is_choosing(&self) -> bool {
        self.typing == Some(Input::Select) && CHOOSING.contains(&self.key.as_str())
    }

    /// Whether the key was down already.
    pub(crate) const fn is_repeated(&self) -> bool {
        self.repeated
    }

    /// Whether it is `stroke` on `platform`.
    ///
    /// The modifiers are the stroke's, no more and no fewer. A symbol is
    /// the exception, since a keyboard may need Shift, `AltGr` or Option to
    /// write it: those are the symbol's own, and are passed over. A key
    /// known by its place is none while `AltGr` is down, which Windows tells
    /// of as Control and Alt: it writes a character there. Option writes one
    /// too, and is a modifier of a stroke all the same, as Apple has it.
    pub(crate) fn is(&self, stroke: &Stroke, platform: Platform) -> bool {
        let alt_graph = self.alt_graph && platform == Platform::Other;
        let wanted = stroke.held(platform);
        let written = match stroke.key() {
            Key::Placed(code) => {
                return *code == self.code && wanted == self.held && !alt_graph;
            }
            Key::Written(written) => written,
        };
        if *written != self.key {
            return false;
        }
        if !is_symbol(written) {
            return wanted == self.held;
        }
        let own = |modifier: &Modifier| match modifier {
            Modifier::Shift => true,
            Modifier::Alt => {
                alt_graph || (platform == Platform::Apple && !wanted.contains(modifier))
            }
            Modifier::Control => alt_graph,
            Modifier::Primary | Modifier::Meta => false,
        };
        let rest = |held: &BTreeSet<Modifier>| -> BTreeSet<Modifier> {
            held.iter().filter(|one| !own(one)).copied().collect()
        };
        rest(&wanted) == rest(&self.held)
    }
}
