//! What `der/`, `der-write/`, `der-tag/`, `pem/armour/`, `pem/unarmour/`
//! and `pem/private/` answer, as the head of the runner writes each.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::{bytes, hex, text, unhex};

/// What `der/` answers: the elements the reader hands out, and what
/// it left.
pub(super) fn read(input: &Value) -> Value {
    let bytes = unhex(&input["hex"]);
    let mut reader = lunarlight_crypto::der::Reader::new(&bytes);
    let mut elements = Vec::new();
    while let Some(element) = reader.any() {
        let mut read = tag_of(element.tag());
        read["content"] = json!(hex(element.content()));
        elements.push(read);
    }
    json!({ "elements": elements, "rest": hex(reader.rest()) })
}

/// A tag as a vector writes it: its class by name, its form and its
/// number.
fn tag_of(tag: lunarlight_crypto::der::Tag) -> Value {
    json!({
        "class": tag.class().name(),
        "constructed": tag.constructed(),
        "number": tag.number(),
    })
}

/// What `der-tag/` answers: the tag the byte is made into, which `der/`
/// reads alike from the byte with an empty content after it, or nothing
/// where it is no tag alone.
pub(super) fn tag(input: &Value) -> Value {
    use lunarlight_crypto::der::{Reader, Tag};
    let byte = u8::try_from(input["byte"].as_u64().unwrap()).unwrap();
    let made = Tag::from_byte(byte);
    assert_eq!(made, Reader::new(&[byte, 0x00]).peek());
    made.map_or(Value::Null, tag_of)
}

/// What `der-write/` answers: the element it writes, which `der/` reads
/// back as it was written.
pub(super) fn write(input: &Value) -> Value {
    use lunarlight_crypto::der::{self, Class, Tag};
    if let Some(number) = input.get("integer") {
        let written = der::integer(&unhex(number));
        let mut reader = der::Reader::new(&written);
        assert!(reader.unsigned().is_some() && reader.rest().is_empty());
        return json!(hex(&written));
    }
    let given = &input["tag"];
    let class = match text(&given["class"]) {
        "universal" => Class::Universal,
        "application" => Class::Application,
        "context" => Class::Context,
        "private" => Class::Private,
        other => panic!("{other} is no class"),
    };
    let number = u32::try_from(given["number"].as_u64().unwrap()).unwrap();
    let tag = Tag::new(class, given["constructed"].as_bool().unwrap(), number);
    let parts: Vec<Vec<u8>> = input["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(unhex)
        .collect();
    let borrowed: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let written = der::write(tag, &borrowed);
    let mut reader = der::Reader::new(&written);
    let read = reader.any().unwrap();
    assert_eq!((read.tag(), read.content()), (tag, &borrowed.concat()[..]));
    assert_eq!(reader.rest(), b"");
    json!(hex(&written))
}

/// What `pem/armour/`, `pem/unarmour/` and `pem/private/` answer.
pub(super) fn pem(case: &str, input: &Value) -> Result<Value, &'static str> {
    use lunarlight_crypto::pem::{self, PemError};
    if case.starts_with("pem/private/") {
        return Ok(private(input));
    }
    if case.starts_with("pem/armour/") {
        let block =
            pem::armour(text(&input["label"]), &bytes(&input["der"])).map_err(PemError::kind)?;
        let read = pem::unarmour(&block).unwrap();
        assert_eq!(read.der(), bytes(&input["der"]));
        return Ok(json!(block));
    }
    let read = pem::unarmour(text(&input["text"])).map_err(PemError::kind)?;
    Ok(json!({ "label": read.label(), "der": STANDARD.encode(read.der()) }))
}

/// What `pem/private/` answers: the label and the lines of the block
/// between its `BEGIN` and its `END`, and how the secret it is in is shown.
fn private(input: &Value) -> Value {
    use lunarlight_crypto::pem;
    use lunarlight_secret::Secret;
    let der = bytes(&input["der"]);
    let der = match input.get("name") {
        Some(name) => Secret::named(text(name), der),
        None => Secret::new(der),
    };
    let block = pem::armour_private(&der);
    let written = block.expose();
    let mut lines: Vec<&str> = written.lines().collect();
    let end = lines.pop().unwrap();
    let begin = lines.remove(0);
    let label = begin
        .strip_prefix("-----BEGIN ")
        .and_then(|rest| rest.strip_suffix("-----"))
        .unwrap();
    assert_eq!(end, format!("-----END {label}-----"));
    assert!(written.ends_with('\n'));
    assert_eq!(lines.concat(), STANDARD.encode(der.expose()));
    json!({ "label": label, "lines": lines, "shown": block.to_string() })
}
