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
