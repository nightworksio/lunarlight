//! Whether an element takes what is typed.

/// The types of an `<input>` that take no text: each is pressed, picked
/// from or slid. Any other type, one a browser does not know among them, is
/// a text field, as HTML has it.
pub(crate) const NO_TEXT: [&str; 10] = [
    "button", "checkbox", "color", "file", "hidden", "image", "radio", "range", "reset", "submit",
];

/// Whether what is typed goes into the element `tag`, an `<input>` of
/// `kind`, or one a person may edit, as `editable` says of it.
///
/// A `<select>` is one too: a letter typed there chooses the option that
/// starts with it. The names are compared without their case, as HTML's
/// are, and `kind` is the type the element answers, `text` where it was
/// given none.
#[must_use]
pub fn takes_text(tag: &str, kind: &str, editable: bool) -> bool {
    let is = |name: &str| tag.eq_ignore_ascii_case(name);
    editable
        || is("textarea")
        || is("select")
        || (is("input") && !NO_TEXT.iter().any(|name| kind.eq_ignore_ascii_case(name)))
}
