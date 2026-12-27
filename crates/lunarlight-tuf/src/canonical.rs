//! What a signature of the repository's is over: canonical JSON, as the
//! specification names it, which is OLPC's and not RFC 8785.
//!
//! The two differ where a text holds a control character, which a key in
//! PEM does at the end of each line: OLPC's form writes the character as it
//! is, so what is signed is often no JSON at all, and escapes the quote and
//! the backslash alone. Members are sorted by the bytes of their keys, no
//! space stands between them, and a number is whole. RFC 8785's form is
//! `lunarlight_json::Document::canonical`.

use lunarlight_json::{Node, Value};

/// `node` as canonical JSON, with every member it has, those that nobody
/// here reads among them: a signature is over them all.
///
/// Nothing where a number in it is not whole, or is `-0`, which canonical
/// JSON has no form for. Nothing recurses past the depth the document was
/// read within.
pub(crate) fn canonical(node: &Node<'_>) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    write(node, &mut out)?;
    Some(out)
}

fn write(node: &Node<'_>, out: &mut Vec<u8>) -> Option<()> {
    match node.value() {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Number(number) => {
            // JSON writes a whole number one way but for `-0`: no `+`, and
            // no zero before another digit.
            let digits = number.strip_prefix('-').unwrap_or(number);
            if number == "-0" || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            out.extend_from_slice(number.as_bytes());
        }
        Value::String(text) => write_text(text, out),
        Value::Array(array) => {
            out.push(b'[');
            for item in array.items() {
                if item.index() > 0 {
                    out.push(b',');
                }
                write(&item, out)?;
            }
            out.push(b']');
        }
        Value::Object(object) => {
            let mut members: Vec<Node<'_>> = object.members().collect();
            members.sort_by_key(Node::name);
            out.push(b'{');
            for (place, member) in members.iter().enumerate() {
                if place > 0 {
                    out.push(b',');
                }
                write_text(member.name(), out);
                out.push(b':');
                write(member, out)?;
            }
            out.push(b'}');
        }
    }
    Some(())
}

/// `text` between quotes, its quotes and backslashes escaped.
fn write_text(text: &str, out: &mut Vec<u8>) {
    out.push(b'"');
    for byte in text.bytes() {
        if matches!(byte, b'"' | b'\\') {
            out.push(b'\\');
        }
        out.push(byte);
    }
    out.push(b'"');
}

#[cfg(test)]
mod tests;
