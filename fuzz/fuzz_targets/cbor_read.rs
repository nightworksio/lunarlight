//! `lunarlight_cbor::Document::read` never stops the process, names a
//! byte within the input when it refuses it, and takes exactly the bytes
//! CTAP2's canonical form writes: what it reads, written again in that
//! form, is the input byte for byte.
//!
//! Every item it reads is read alone the same, and the item the bytes
//! begin with is read the same whatever follows it.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_cbor::{Document, Item, Limits, Value};

/// The head of major type `major` carrying `argument`, in its fewest bytes.
fn head(major: u8, argument: u64, out: &mut Vec<u8>) {
    let kind = major << 5;
    match argument {
        0..=23 => out.push(kind | argument as u8),
        24..=0xff => out.extend([kind | 24, argument as u8]),
        0x100..=0xffff => {
            out.push(kind | 25);
            out.extend((argument as u16).to_be_bytes());
        }
        0x1_0000..=0xffff_ffff => {
            out.push(kind | 26);
            out.extend((argument as u32).to_be_bytes());
        }
        _ => {
            out.push(kind | 27);
            out.extend(argument.to_be_bytes());
        }
    }
}

/// `item` written in canonical form, as an encoder that knows nothing of
/// the bytes it was read from writes it.
fn written(item: &Item<'_>, out: &mut Vec<u8>) {
    match item.value() {
        Value::Integer(integer) => {
            let value = integer.to_i128();
            if value < 0 {
                head(1, (-1 - value) as u64, out);
            } else {
                head(0, value as u64, out);
            }
        }
        Value::Bytes(bytes) => {
            head(2, bytes.len() as u64, out);
            out.extend(bytes);
        }
        Value::Text(text) => {
            head(3, text.len() as u64, out);
            out.extend(text.as_bytes());
        }
        Value::Array(items) => {
            head(4, items.len() as u64, out);
            for each in items {
                written(&each, out);
            }
        }
        Value::Map(entries) => {
            head(5, entries.len() as u64, out);
            for (key, value) in entries {
                written(&key, out);
                written(&value, out);
            }
        }
        Value::Bool(false) => out.push(0xf4),
        Value::Bool(true) => out.push(0xf5),
        Value::Null => out.push(0xf6),
    }
}

/// Every item within `item`, and `item` itself, each read alone.
fn alone(item: &Item<'_>) {
    let again = Document::read(item.raw(), Limits::new()).expect("an item reads alone");
    assert_eq!(again.root().raw(), item.raw());
    match item.value() {
        Value::Array(items) => items.for_each(|each| alone(&each)),
        Value::Map(entries) => entries.for_each(|(key, value)| {
            alone(&key);
            alone(&value);
        }),
        _ => {}
    }
}

fuzz_target!(|data: &[u8]| {
    let limits = Limits::new();
    match Document::read(data, limits) {
        Ok(document) => {
            assert_eq!(document.length(), data.len());
            let mut out = Vec::new();
            written(&document.root(), &mut out);
            assert_eq!(out, data, "what is read is written again as it came");
            alone(&document.root());
            let mut longer = data.to_vec();
            longer.extend([0xff, 0x00]);
            let prefix = Document::read_prefix(&longer, limits.bytes(usize::MAX))
                .expect("the item the bytes begin with");
            assert_eq!(prefix.length(), data.len());
        }
        Err(error) => {
            if let Some(at) = error.position() {
                assert!(at <= data.len(), "{error:?}");
            }
        }
    }
});
