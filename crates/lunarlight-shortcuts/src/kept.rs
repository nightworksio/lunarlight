//! Who else uses a stroke: the system, a screen reader or the browser.

use crate::stroke::{SPACE, is_single};
use crate::{Modifier, Platform, Stroke};

/// Who uses a stroke already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Keeper {
    /// The system, or a browser that never hands it to a page: a page that
    /// listed it would wait for a press that does not come, or, with Tab,
    /// take away how a person without a mouse moves through it.
    System,
    /// A screen reader, whose own commands it begins.
    Assistive,
    /// A browser or another, which hands it to the page first: what it does
    /// there is lost to the person where a page takes it.
    Browser,
}

impl Keeper {
    /// Every keeper, the one who gives least first.
    pub const ALL: [Self; 3] = [Self::System, Self::Assistive, Self::Browser];

    /// The keeper's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Assistive => "assistive",
            Self::Browser => "browser",
        }
    }
}

lunarlight_named::named!(Keeper);

/// The letters that with the platform's modifier, Shift held or not, open
/// and close windows, tabs and the browser itself.
pub(crate) const CLOSING: [&str; 4] = ["n", "q", "t", "w"];

/// The keys that move, scroll, press and delete by themselves, and with a
/// modifier go back a page or to its end.
pub(crate) const MOVING: [&str; 11] = [
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "ArrowUp",
    "Backspace",
    "End",
    "Enter",
    "Home",
    "PageDown",
    "PageUp",
    "Space",
];

/// The keys that open a browser's quick search of a page by themselves.
pub(crate) const FINDING: [&str; 2] = ["'", "/"];

/// The function keys a browser or a system gives work to.
pub(crate) const FUNCTIONS: [&str; 12] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
];

/// Who uses `stroke` already on `platform`, where anyone does: the one who
/// gives least of those who do.
///
/// - The system: Tab, whatever is held; Space and Escape with a modifier
///   other than Shift; the Windows key with anything; Alt with a function
///   key; and what opens or closes a window or a tab.
/// - A screen reader: Insert, and Control with Option on an Apple keyboard.
/// - A browser: a character with any modifier but Shift, since every letter
///   and digit is a command of one of them; the keys that move and scroll;
///   the function keys; and `/` and `'`, which search the page.
///
/// The keys to keep clear of are those the ARIA Authoring Practices Guide
/// names under Keyboard Shortcuts, and the browsers' own lists.
#[must_use]
pub fn keeper(stroke: &Stroke, platform: Platform) -> Option<Keeper> {
    let usual = stroke.key().usual();
    let usual = usual.as_str();
    let held = stroke.held(platform);
    let has = |modifier: Modifier| held.contains(&modifier);
    let apple = platform == Platform::Apple;
    let bare = stroke.is_bare();
    let function = FUNCTIONS.contains(&usual);

    let system = usual == "Tab"
        || (!bare && (usual == SPACE || usual == "Escape"))
        || (has(Modifier::Meta) && !apple)
        || (has(Modifier::Alt) && !apple && function)
        || (has(platform.primary()) && CLOSING.contains(&usual));
    if system {
        return Some(Keeper::System);
    }
    if usual == "Insert" || (apple && has(Modifier::Control) && has(Modifier::Alt)) {
        return Some(Keeper::Assistive);
    }
    let browser = function
        || MOVING.contains(&usual)
        || (!bare && is_single(usual))
        || (bare && FINDING.contains(&usual));
    browser.then_some(Keeper::Browser)
}
