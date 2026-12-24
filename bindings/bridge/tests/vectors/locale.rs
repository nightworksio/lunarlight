//! `vectors/locale/`, through the surface's `locale` module.

#![cfg(feature = "locale")]

use crate::surface::Failure;
use crate::surface::locale::{
    AcceptLanguage, Range, Tag, fallbacks, filter, is_iso_639_1, lookup, read_any_spelled,
    read_spelled, shortened, write_spelled,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use lunarlight_testkit::vectors::{answer_every, described};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/locale");

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// The keys of an input that stand beside what is asked.
const SIDES: [&str; 4] = ["available", "spelling", "base64", "language"];

/// The texts of a list such as `nl-BE, en`, as the JSON list the bridge
/// takes.
fn listed(text: &str) -> String {
    json!(text.split(", ").collect::<Vec<_>>()).to_string()
}

/// The tag at `position` of `available`, or `null`.
fn chosen(position: &str, available: &[&str]) -> Value {
    json(position).as_u64().map_or(Value::Null, |at| {
        json!(available[usize::try_from(at).unwrap()])
    })
}

fn parse(bytes: &[u8]) -> Result<Value, Failure> {
    let read = Tag::parse(bytes);
    // A range is refused for its length and its bytes as a tag is.
    if let Err(failure) = &read
        && ["too_long", "not_utf8"].contains(&failure.kind)
    {
        assert_eq!(Range::parse(bytes).unwrap_err().kind, failure.kind);
    }
    Ok(json(&read?.parts()))
}

fn canonical(text: &str) -> Result<Value, Failure> {
    let canonical = Tag::parse(text.as_bytes())?.canonical();
    assert_eq!(canonical.canonical(), canonical);
    Ok(json!(canonical.text()))
}

fn accepted(accept: &AcceptLanguage, available: &[&str]) -> Result<Value, Failure> {
    let chosen = chosen(&accept.lookup(&json!(available).to_string())?, available);
    Ok(json!({
        "ranges": json(&accept.ranges()),
        "refused": json(&accept.refused()),
        "lookup": chosen,
    }))
}

fn written(spelling: &str, tag: &Tag) -> Result<Value, Failure> {
    Ok(json!({ "tag": tag.text(), "written": write_spelled(spelling, tag)? }))
}

/// The tag `bytes` spell in whichever system wrote them, that system, and
/// the tag written back in it.
fn spelled(bytes: &[u8]) -> Result<Value, Failure> {
    let (tag, spelling) = read_any_spelled(bytes)?;
    Ok(json!({
        "tag": tag.text(),
        "spelling": spelling,
        "written": write_spelled(spelling, &tag)?,
    }))
}

fn write(spelling: &str, text: &str) -> Result<Value, Failure> {
    let tag = Tag::parse(text.as_bytes())?;
    let written = write_spelled(spelling, &tag)?;
    assert_eq!(
        read_spelled(spelling, written.as_bytes()).map(|read| read.text()),
        Ok(tag.text())
    );
    Ok(json!(written))
}

/// The tag, or the kind of the failure it is refused with.
fn either(tag: &Result<Tag, Failure>) -> Value {
    match tag {
        Ok(tag) => json!(tag.text()),
        Err(failure) => json!({ "error": failure.kind }),
    }
}

fn likely(text: &str) -> Result<Value, Failure> {
    let tag = Tag::parse(text.as_bytes())?;
    let (max, min) = (tag.maximize(), tag.minimize());
    if let (Ok(max), Ok(min)) = (&max, &min) {
        assert_eq!(min.maximize().as_ref(), Ok(max), "{text}");
        assert_eq!(max.minimize().as_ref(), Ok(min), "{text}");
    }
    Ok(json!({ "maximize": either(&max), "minimize": either(&min) }))
}

/// What `answer` gives for each of the texts, under the text.
fn each(texts: &Value, answer: impl Fn(&str) -> Result<Value, Failure>) -> Value {
    described::texts(texts)
        .unwrap()
        .into_iter()
        .map(|text| {
            let answer = answer(text).unwrap_or_else(|failure| json!({ "error": failure.kind }));
            (text.to_owned(), answer)
        })
        .collect()
}

fn answer(input: &Value) -> Value {
    let available = described::texts(&input["available"]).unwrap();
    let all = json!(available).to_string();
    let spelling = input["spelling"].as_str().unwrap_or_default();
    let (asked, given) = input
        .as_object()
        .unwrap()
        .iter()
        .find(|(key, _)| !SIDES.contains(&key.as_str()))
        .unwrap();
    if input["base64"] == json!(true) {
        let bytes = |text: &str| STANDARD.decode(text).unwrap();
        return match asked.as_str() {
            "parse" => each(given, |text| parse(&bytes(text))),
            "accept" => each(given, |text| {
                accepted(&AcceptLanguage::read(&bytes(text)), &available)
            }),
            "read" => each(given, |text| {
                written(spelling, &read_spelled(spelling, &bytes(text))?)
            }),
            "spelled" => each(given, |text| spelled(&bytes(text))),
            other => panic!("{other} is not asked of bytes"),
        };
    }
    match asked.as_str() {
        "parse" => each(given, |text| parse(text.as_bytes())),
        "canonical" => each(given, canonical),
        "validate" => each(given, |text| {
            Tag::parse(text.as_bytes())?.validate()?;
            Ok(json!(true))
        }),
        "fallbacks" => each(given, |text| Ok(json(&fallbacks(&listed(text))?))),
        "filter" => each(given, |text| {
            let positions = json(&filter(&listed(text), &all)?);
            let tags = positions.as_array().unwrap().iter();
            Ok(tags.map(|at| chosen(&at.to_string(), &available)).collect())
        }),
        "lookup" => each(given, |text| {
            Ok(chosen(&lookup(&listed(text), &all)?, &available))
        }),
        "accept" => each(given, |text| {
            accepted(&AcceptLanguage::read(text.as_bytes()), &available)
        }),
        "read" => each(given, |text| {
            written(spelling, &read_spelled(spelling, text.as_bytes())?)
        }),
        "write" => each(given, |text| write(spelling, text)),
        "spelled" => each(given, |text| spelled(text.as_bytes())),
        "likely" => each(given, likely),
        "shortened" => each(given, |text| Ok(json(&shortened(text)))),
        "names" => each(given, |text| {
            let tag = Tag::parse(text.as_bytes())?;
            Ok(json!({ "english": tag.english_name(), "own": tag.own_name() }))
        }),
        "named" => each(given, |text| {
            Ok(json!(Tag::named(text.as_bytes()).map(|tag| tag.text())))
        }),
        "direction" => each(given, |text| {
            Ok(json!(Tag::parse(text.as_bytes())?.direction()))
        }),
        "iso_639_1" => each(given, |text| Ok(json!(is_iso_639_1(text.as_bytes())))),
        "address_words" => each(given, |text| {
            Ok(json(&Tag::parse(text.as_bytes())?.addressing()))
        }),
        "address_marks" => {
            let language = Tag::parse(input["language"].as_str().unwrap().as_bytes()).unwrap();
            each(given, |text| Ok(json(&language.address_marks(text))))
        }
        other => panic!("{other} is nothing to ask"),
    }
}

#[test]
fn every_locale_vector_is_answered_through_the_bridge() {
    let ran = answer_every(
        lunarlight_testkit::vectors::read(VECTORS).unwrap(),
        |text| {
            let mut vector = json(&text);
            let answer = json!({ "ok": answer(&vector["input"]) });
            (vector["expect"].take(), answer)
        },
    )
    .unwrap();
    assert!(ran > 0, "vectors/locale holds no vector");
}
