//! The keys that walk through a part, and the step each is.

use crate::Direction;

/// A key a part of a page answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// The arrow up.
    Up,
    /// The arrow down.
    Down,
    /// The arrow to the left.
    Left,
    /// The arrow to the right.
    Right,
    /// Home.
    Home,
    /// End.
    End,
    /// Page Up.
    PageUp,
    /// Page Down.
    PageDown,
    /// Enter.
    Enter,
    /// The space bar.
    Space,
}

impl Key {
    /// Every key.
    pub const ALL: [Self; 10] = [
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Home,
        Self::End,
        Self::PageUp,
        Self::PageDown,
        Self::Enter,
        Self::Space,
    ];

    /// The key's name, the value of `KeyboardEvent.key`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Up => "ArrowUp",
            Self::Down => "ArrowDown",
            Self::Left => "ArrowLeft",
            Self::Right => "ArrowRight",
            Self::Home => "Home",
            Self::End => "End",
            Self::PageUp => "PageUp",
            Self::PageDown => "PageDown",
            Self::Enter => "Enter",
            Self::Space => " ",
        }
    }
}

lunarlight_named::named!(Key);

/// A key as it was pressed: alone, or with Shift, by which a person chooses
/// the rows they walk over. No part answers one with another modifier, which
/// is a shortcut's or the browser's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pressed {
    /// The key.
    pub key: Key,
    /// Whether Shift was held.
    pub shift: bool,
}

impl Pressed {
    /// The key, where it was pressed alone.
    #[must_use]
    pub const fn alone(self) -> Option<Key> {
        if self.shift { None } else { Some(self.key) }
    }
}

impl From<Key> for Pressed {
    /// `key` pressed alone.
    fn from(key: Key) -> Self {
        Self { key, shift: false }
    }
}

/// The line a part's elements are on, which says the arrows that walk it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Axis {
    /// One below the other: the arrows up and down.
    Vertical,
    /// Side by side: the arrows left and right, whose meaning follows the
    /// direction the part is shown in.
    Horizontal,
}

impl Axis {
    /// Both lines.
    pub const ALL: [Self; 2] = [Self::Vertical, Self::Horizontal];

    /// The line's name, the value of `aria-orientation`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Vertical => "vertical",
            Self::Horizontal => "horizontal",
        }
    }
}

lunarlight_named::named!(Axis);

/// An end of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Edge {
    /// Before its first row.
    Start,
    /// After its last.
    End,
}

impl Edge {
    /// Both ends.
    pub const ALL: [Self; 2] = [Self::Start, Self::End];

    /// The end's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::End => "end",
        }
    }
}

lunarlight_named::named!(Edge);

/// A step through a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// To the one before.
    Previous,
    /// To the one after.
    Next,
    /// To the first.
    First,
    /// To the last.
    Last,
    /// Back by what is in view.
    PageBack,
    /// On by what is in view.
    PageOn,
}

impl Step {
    /// Every step.
    pub const ALL: [Self; 6] = [
        Self::Previous,
        Self::Next,
        Self::First,
        Self::Last,
        Self::PageBack,
        Self::PageOn,
    ];

    /// The step's name, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Previous => "previous",
            Self::Next => "next",
            Self::First => "first",
            Self::Last => "last",
            Self::PageBack => "page_back",
            Self::PageOn => "page_on",
        }
    }

    /// The end this step goes towards.
    #[must_use]
    pub const fn towards(self) -> Edge {
        match self {
            Self::Previous | Self::First | Self::PageBack => Edge::Start,
            Self::Next | Self::Last | Self::PageOn => Edge::End,
        }
    }

    /// The step `key` is along `axis`, in a part shown in `direction`, where
    /// it is one. In a line that runs from right to left the next is on the
    /// left, so the arrow to the left goes to it.
    #[must_use]
    pub const fn of(key: Key, axis: Axis, direction: Direction) -> Option<Self> {
        match (key, axis, direction) {
            (Key::Up, Axis::Vertical, _)
            | (Key::Left, Axis::Horizontal, Direction::Ltr)
            | (Key::Right, Axis::Horizontal, Direction::Rtl) => Some(Self::Previous),
            (Key::Down, Axis::Vertical, _)
            | (Key::Right, Axis::Horizontal, Direction::Ltr)
            | (Key::Left, Axis::Horizontal, Direction::Rtl) => Some(Self::Next),
            (Key::Home, _, _) => Some(Self::First),
            (Key::End, _, _) => Some(Self::Last),
            (Key::PageUp, _, _) => Some(Self::PageBack),
            (Key::PageDown, _, _) => Some(Self::PageOn),
            _ => None,
        }
    }
}

lunarlight_named::named!(Step);
