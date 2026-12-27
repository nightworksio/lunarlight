//! What an element takes of what is typed.

/// The types of an `<input>` that take no text: each is pressed, picked
/// from or slid. Any other type, one a browser does not know among them, is
/// a text field, as HTML has it.
pub(crate) const NO_TEXT: [&str; 10] = [
    "button", "checkbox", "color", "file", "hidden", "image", "radio", "range", "reset", "submit",
];

/// The keys a `<select>` is opened and gone through by. A browser gives them
/// a use with a modifier too: Alt with the arrow down opens it.
pub(crate) const CHOOSING: [&str; 8] = [
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "ArrowUp",
    "End",
    "Home",
    "PageDown",
    "PageUp",
];

/// An element that takes what is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Input {
    /// A text is written in it.
    Text,
    /// A `<select>`: a letter chooses the option that starts with it, and
    /// the arrows go through them, with a modifier too.
    Select,
}

impl Input {
    /// Both kinds.
    pub const ALL: [Self; 2] = [Self::Text, Self::Select];

    /// The kind's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Select => "select",
        }
    }

    /// What the element `tag` is, an `<input>` of `kind`, or one a person
    /// may edit, as `editable` says of it. Nothing where nothing is typed in
    /// it.
    ///
    /// The names are compared without their case, as HTML's are, and `kind`
    /// is the type the element answers, `text` where it was given none.
    #[must_use]
    pub fn of(tag: &str, kind: &str, editable: bool) -> Option<Self> {
        let is = |name: &str| tag.eq_ignore_ascii_case(name);
        if is("select") {
            return Some(Self::Select);
        }
        let text = editable
            || is("textarea")
            || (is("input") && !NO_TEXT.iter().any(|name| kind.eq_ignore_ascii_case(name)));
        text.then_some(Self::Text)
    }
}

lunarlight_named::named!(Input);
