//! A colour, as a style sheet and a design file write one.

/// Whether `text` is a colour in hex: `#` and three, four, six or eight
/// hex digits of either case, `#fff`, `#fffa`, `#ffffff` and `#ffffff80`,
/// the forms CSS reads, with alpha or without.
pub(crate) fn is_color(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|digits| {
        matches!(digits.len(), 3 | 4 | 6 | 8)
            && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
    })
}
