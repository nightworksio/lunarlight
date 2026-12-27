//! A text that is copied for the person, and what is left where it is not.

/// Why a text is not on the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Uncopied {
    /// The page has no clipboard: a browser gives one only to a page that
    /// came by `https` or from the person's own machine.
    Missing,
    /// The browser refused it: the person's setting, or a permissions policy
    /// of the page or of the one it is framed in.
    Refused,
    /// Nobody had just pressed anything, which a browser may ask for.
    /// Pressing again helps.
    Gesture,
    /// The page did not have the focus, as where the person is in another
    /// window or in the browser's own tools.
    Unfocused,
    /// The browser tried and could not.
    Failed,
}

impl Uncopied {
    /// Every reason.
    pub const ALL: [Self; 5] = [
        Self::Missing,
        Self::Refused,
        Self::Gesture,
        Self::Unfocused,
        Self::Failed,
    ];

    /// The reason's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Refused => "refused",
            Self::Gesture => "gesture",
            Self::Unfocused => "unfocused",
            Self::Failed => "failed",
        }
    }
}

lunarlight_named::named!(Uncopied);

/// What a browser calls each of its refusals, whichever the reason.
const NOT_ALLOWED: &str = "NotAllowedError";

/// What a page was as it asked for a text to be copied. It holds nothing of
/// the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Copying {
    /// Whether the page has a clipboard that is written to.
    pub there: bool,
    /// Whether the page had the focus.
    pub focused: bool,
    /// Whether the person had just pressed something. Nothing where the
    /// browser does not say.
    pub gesture: Option<bool>,
}

impl Copying {
    /// Why the text was not copied, where the browser threw an error named
    /// `thrown`.
    ///
    /// A browser refuses by one name whatever the reason, so the reason is
    /// told by what the page was. It is the likeliest and not a certain one:
    /// a page with neither the focus nor a gesture may be refused by a
    /// setting too, which shows once the person presses again.
    #[must_use]
    pub fn uncopied(self, thrown: &str) -> Uncopied {
        if !self.there {
            Uncopied::Missing
        } else if thrown != NOT_ALLOWED {
            Uncopied::Failed
        } else if !self.focused {
            Uncopied::Unfocused
        } else if self.gesture == Some(false) {
            Uncopied::Gesture
        } else {
            Uncopied::Refused
        }
    }
}

/// The types of an `<input>` whose text is selected whole and copied by
/// hand. A browser copies nothing out of a password's field, and selects
/// nothing in one that is picked from.
const BY_HAND: [&str; 6] = ["email", "number", "search", "tel", "text", "url"];

/// How an element is selected, for the person to copy its text by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ByHand {
    /// By its own `select`, once it has the focus.
    Field,
    /// By what is in it, as a text of the page is.
    Contents,
    /// Not at all: nothing would be copied out of it.
    Nothing,
}

impl ByHand {
    /// Every way.
    pub const ALL: [Self; 3] = [Self::Field, Self::Contents, Self::Nothing];

    /// The way's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Field => "field",
            Self::Contents => "contents",
            Self::Nothing => "nothing",
        }
    }

    /// How the element `tag` is selected, an `<input>` of `kind`. The names
    /// are compared without their case, as HTML's are, and `kind` is the
    /// type the element answers, `text` where it was given none.
    #[must_use]
    pub fn of(tag: &str, kind: &str) -> Self {
        let is = |name: &str| tag.eq_ignore_ascii_case(name);
        let texts = || BY_HAND.iter().any(|name| kind.eq_ignore_ascii_case(name));
        if is("textarea") || (is("input") && texts()) {
            Self::Field
        } else if is("input") || is("select") || is("button") {
            Self::Nothing
        } else {
            Self::Contents
        }
    }
}

lunarlight_named::named!(ByHand);
