//! What an element is to have, as values.

/// One attribute of an element: its value, or that it is not to have it.
///
/// A part answers every attribute it has a say in each time it is asked,
/// those the element is to lose among them, so whoever puts them on an
/// element needs to remember nothing.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Attribute {
    /// The attribute's name, as HTML writes it.
    pub name: &'static str,
    /// Its value, or nothing where the element is not to have it.
    pub value: Option<String>,
}

/// The attribute `name` with `value`.
pub(crate) fn has(name: &'static str, value: &str) -> Attribute {
    may(name, Some(value.to_owned()))
}

/// The attribute `name` with `value`, where there is one.
pub(crate) const fn may(name: &'static str, value: Option<String>) -> Attribute {
    Attribute { name, value }
}

/// The attribute `name` with the value `true` or `false`.
pub(crate) fn says(name: &'static str, value: bool) -> Attribute {
    has(name, if value { "true" } else { "false" })
}

/// The `id` of what is known by `key` within the element `of`.
///
/// Attributes such as `aria-activedescendant` name an element by its `id`,
/// and those that name several part them by white space. A key may hold
/// anything, so all but ASCII's letters and digits and `-` are written as
/// their code point between two `_`, and two keys never share an `id`.
#[must_use]
pub fn id(of: &str, key: &str) -> String {
    let escaped: String = key
        .chars()
        .map(|one| {
            if one.is_ascii_alphanumeric() || one == '-' {
                one.to_string()
            } else {
                format!("_{:x}_", u32::from(one))
            }
        })
        .collect();
    format!("{of}-{escaped}")
}
