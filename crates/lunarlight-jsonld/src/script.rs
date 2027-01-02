//! JSON-LD written into a page, so that no value can end its element.
//!
//! The text of a script element runs to the first `</script`, and a `<!--`
//! in it changes where that is, whatever the JSON around them says. A
//! value a stranger gave, a review or a name, could otherwise close the
//! element and write markup of its own after it. Every `<` is written as
//! `\u003c`, which JSON reads back as `<`, so no markup can start in it.
//! Every `&` is written as `\u0026`, so a reader that reads the references
//! HTML writes in a script, as some do, finds none, and a `&quot;` in a
//! string cannot end it there. The data reads as it was given.

use lunarlight_json::{Limits, Options, parse};

/// `json`, a JSON text, as the text of a script element: each `<` written
/// as `\u003c` and each `&` as `\u0026`, which can only stand in a string
/// and which every reader reads back as itself, and a byte order mark
/// before it left out, as `JSON.parse` takes none. Everything else stays
/// as it is written.
///
/// # Errors
///
/// `json`'s refusal where the text is not one JSON value, or is past
/// `limits`: a text that is not JSON is not written as though it were.
pub fn script_text(json: &str, limits: Limits) -> Result<String, lunarlight_json::Error> {
    parse(json, &Options::new().limits(limits))?;
    let json = json.strip_prefix('\u{feff}').unwrap_or(json);
    let mut text = String::with_capacity(json.len());
    for char in json.chars() {
        match char {
            '<' => text.push_str("\\u003c"),
            '&' => text.push_str("\\u0026"),
            char => text.push(char),
        }
    }
    Ok(text)
}

/// `json` as a whole script element that holds JSON-LD:
/// `<script type="application/ld+json">`, the text [`script_text`] writes,
/// and `</script>`.
///
/// # Errors
///
/// What [`script_text`] refuses.
pub fn script(json: &str, limits: Limits) -> Result<String, lunarlight_json::Error> {
    let text = script_text(json, limits)?;
    Ok(format!(
        "<script type=\"{}\">{text}</script>",
        crate::page::TYPE
    ))
}

#[cfg(test)]
mod tests;
