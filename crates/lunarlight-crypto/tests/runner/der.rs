//! What `der/`, `der-write/`, `pem/armour/` and `pem/unarmour/` answer, as
//! the head of the runner writes each.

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
        let tag = element.tag();
        elements.push(json!({
            "class": tag.class().name(),
            "constructed": tag.constructed(),
            "number": tag.number(),
            "content": hex(element.content()),
        }));
    }
    json!({ "elements": elements, "rest": hex(reader.rest()) })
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

/// What `pem/armour/` and `pem/unarmour/` answer.
pub(super) fn pem(case: &str, input: &Value) -> Result<Value, &'static str> {
    use lunarlight_crypto::pem::{self, PemError};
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
