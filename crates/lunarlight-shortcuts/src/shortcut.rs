//! One shortcut, and the scope it holds in.

use crate::Keys;

/// Where shortcuts hold: a page, a panel, an open dialog. While a scope is
/// open it covers those opened before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Scope<S> {
    pub(crate) name: S,
    pub(crate) alone: bool,
}

impl<S> Scope<S> {
    /// The scope `name`, whose keys win over the same keys below it. The
    /// other shortcuts below hold on.
    #[must_use]
    pub const fn over(name: S) -> Self {
        Self { name, alone: false }
    }

    /// The scope `name`, below which nothing holds while it is open, as for
    /// a modal dialog: what is behind one is out of reach.
    #[must_use]
    pub const fn alone(name: S) -> Self {
        Self { name, alone: true }
    }
}

/// Whether a shortcut holds while a text is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Typing {
    /// Where its first stroke carries a modifier that keeps it from writing
    /// a character: on an Apple keyboard Option does with an arrow, and
    /// writes one with a letter. A stroke that would write one writes it, and
    /// one with an arrow, Home, End or a page's key is a `<select>`'s own.
    #[default]
    Modified,
    /// Whatever its keys are, as Escape that leaves the field.
    Always,
    /// Never, as `Primary+z` where the field undoes its own changes.
    Never,
}

impl Typing {
    /// Every way, the default first.
    pub const ALL: [Self; 3] = [Self::Modified, Self::Always, Self::Never];

    /// The way's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Modified => "modified",
            Self::Always => "always",
            Self::Never => "never",
        }
    }
}

lunarlight_named::named!(Typing);

/// How a person is spared a shortcut made of characters alone, which WCAG
/// 2.2 asks of each in 2.1.4, Character Key Shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Way {
    /// The application has a setting that turns it off or gives it other
    /// keys, by [`Shortcuts::turn`](crate::Shortcuts::turn) and
    /// [`Shortcuts::remap`](crate::Shortcuts::remap).
    Setting,
    /// Its scope is open only while the part of the page it is for has the
    /// focus. The lowest scope is always open, so none in it is.
    Focus,
}

impl Way {
    /// Both ways.
    pub const ALL: [Self; 2] = [Self::Setting, Self::Focus];

    /// The way's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Setting => "setting",
            Self::Focus => "focus",
        }
    }
}

lunarlight_named::named!(Way);

/// A shortcut: its keys, what it does and where it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut<A, S> {
    pub(crate) does: A,
    pub(crate) label: String,
    pub(crate) scope: S,
    pub(crate) keys: Vec<Keys>,
    pub(crate) typing: Typing,
    pub(crate) repeats: bool,
    pub(crate) takes_over: bool,
    pub(crate) way: Option<Way>,
}

impl<A, S> Shortcut<A, S> {
    /// `keys` do `does` while `scope` holds. `label` says it to a person,
    /// in the language of the page, for the help.
    #[must_use]
    pub fn new(does: A, label: &str, scope: S, keys: Keys) -> Self {
        Self {
            does,
            label: label.to_owned(),
            scope,
            keys: vec![keys],
            typing: Typing::Modified,
            repeats: false,
            takes_over: false,
            way: None,
        }
    }

    /// With `keys` doing the same.
    #[must_use]
    pub fn or(mut self, keys: Keys) -> Self {
        self.keys.push(keys);
        self
    }

    /// Holding while a text is typed as `typing` says.
    #[must_use]
    pub const fn typing(mut self, typing: Typing) -> Self {
        self.typing = typing;
        self
    }

    /// Done again and again while its last key is held down.
    #[must_use]
    pub const fn repeats(mut self) -> Self {
        self.repeats = true;
        self
    }

    /// Taking its keys over from the browser that uses them, on purpose.
    #[must_use]
    pub const fn takes_over(mut self) -> Self {
        self.takes_over = true;
        self
    }

    /// Made of characters alone, and a person is spared it by `way`.
    #[must_use]
    pub const fn character(mut self, way: Way) -> Self {
        self.way = Some(way);
        self
    }
}
