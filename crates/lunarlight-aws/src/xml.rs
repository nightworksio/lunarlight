//! What the readers of AWS's XML share.

/// The text between the first `<name>` of `text` and the `</name>` after
/// it, as S3 writes each element of its error document and STS each of its
/// answer: with no attribute.
pub(crate) fn element<'t>(text: &'t str, name: &str) -> Option<&'t str> {
    let (_, after) = text.split_once(&format!("<{name}>"))?;
    let (inside, _) = after.split_once(&format!("</{name}>"))?;
    Some(inside)
}
