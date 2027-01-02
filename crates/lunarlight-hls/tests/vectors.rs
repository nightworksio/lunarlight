//! The shared vectors of `vectors/hls/`, run through this crate.
//!
//! # The shape of a vector
//!
//! Every integer a playlist writes is answered as its decimal digits in a
//! string, since one may be as large as 2⁶⁴ − 1.
//!
//! - `read/…`: `input` has the playlist, as `playlist`, its text, or as
//!   `playlist_base64`, its bytes, where they are not UTF-8 or open with a
//!   byte order mark. It may have `address`, the address it was fetched
//!   from; `imported`, the multivariant playlist's variables as a list of
//!   `[name, value]`; and `limits`, `{ "bytes", "lines", "expanded" }`,
//!   without which the defaults hold (16 MiB, 262,144 lines, 16 MiB).
//!   `expect` is `{ "ok": { "kind", "version", "tags", "addresses",
//!   "skipped", "variables" } }`: `kind` is `media`, `multivariant` or
//!   `either`;
//!   `version` is `EXT-X-VERSION`'s or `null`; each tag is `{ "line",
//!   "name", "value", "attributes" }`, `value` all after the first `:` as
//!   written or `null`, and `attributes` a list of `[name, value]`, each
//!   value with its variables replaced and its quotes where it is quoted;
//!   each address is `{ "line", "role", "tag", "attribute", "written",
//!   "reference", "resolved" }`, `role` `segment`, `variant` or
//!   `attribute`, `written` the bytes a rewrite replaces, `reference` with
//!   its variables replaced, and `resolved` the address resolved or
//!   `null`; each skipped line is `{ "line", "reason" }`; `variables` is a
//!   list of `[name, value]` in the order they were defined.
//! - `value/…`: `input` is `{ "value" }`, one attribute value as written.
//!   `expect` is `{ "ok": null }` where it is none, and otherwise each
//!   reading of it, `null` where it is not of that type: `quoted`, `list`
//!   (the items of a quoted string), `enumerated`, `integer`, `hex` (the
//!   digits after `0x`), `hex_bytes` (its bytes in small hexadecimal),
//!   `float` and `signed_float` (the text, where it reads as one), and
//!   `resolution` (`[width, height]`).
//! - `rewrite/…`: `input` is that of `read/…` and `replace`, an object of
//!   the new address by an address's `reference`. `expect` is
//!   `{ "ok": <the text written> }`.
//! - `every/…`: `input` is that of `rewrite/…`, a text that need not be a
//!   playlist. `expect` is `{ "ok": { "addresses", "written" } }`: every
//!   address [`read_every`] finds, each as `read/…` writes one, and the text
//!   with those `replace` names replaced. The whole value of a tag is of the
//!   role `attribute` with its `tag`, and `null` for its `attribute`.
//!
//! An error is its kind: `too_large`, `too_many_lines`, `too_expanded`,
//! `encoding`, `byte_order_mark`, `control_character`, `not_a_playlist`,
//! `bad_tag`, `bad_attributes`, `repeated_attribute`, `repeated_tag`,
//! `mixed_kinds`, `variant_without_address`, `unquoted_address`,
//! `empty_address`, `bad_define`, `repeated_variable`,
//! `undefined_variable`, `unimported_variable`, `missing_query_parameter`,
//! `bad_query_parameter`, `relative_base` or `bad_replacement`.
//!
//! The cases of `read/rfc8216/` are the examples of RFC 8216 §8, and those
//! of `read/rfc8216bis/` the examples of the second edition's §9 that the
//! first does not have; each case names its section. An address is
//! resolved as `vectors/http/resolve/` says.
//!
//! An implementation finds each address of a `read/` case among every one
//! of its text.
//!
//! # Every rewrite reads back
//!
//! An implementation reads back every text a `rewrite/` case writes, and
//! its addresses are those the case replaced, in their places.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use lunarlight_encoding::decode_base64;
    use lunarlight_hls::{Address, Limits, Options, Playlist, Value, Variables, read, read_every};
    use lunarlight_testkit::vectors::{Vector, hex};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Reading {
        #[serde(rename = "playlist")]
        text: Option<String>,
        #[serde(rename = "playlist_base64")]
        bytes: Option<String>,
        address: Option<String>,
        imported: Option<Vec<(String, String)>>,
        limits: Option<Bounds>,
        replace: Option<BTreeMap<String, String>>,
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: usize,
        lines: usize,
        expanded: usize,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Typing {
        value: String,
    }

    impl Reading {
        fn bytes(&self, case: &str) -> Vec<u8> {
            match (&self.text, &self.bytes) {
                (Some(text), None) => text.clone().into_bytes(),
                (None, Some(encoded)) => decode_base64(encoded).unwrap(),
                _ => panic!("{case}: give `playlist` or `playlist_base64`"),
            }
        }

        fn options(&self) -> Options {
            let mut options = Options::new();
            if let Some(bounds) = self.limits {
                options = options.limits(
                    Limits::default()
                        .bytes(bounds.bytes)
                        .lines(bounds.lines)
                        .expanded(bounds.expanded),
                );
            }
            if let Some(address) = &self.address {
                options = options.address(address.as_str());
            }
            if let Some(imported) = &self.imported {
                let variables = imported
                    .iter()
                    .try_fold(Variables::new(), |variables, (name, value)| {
                        variables.with(name, value)
                    })
                    .unwrap();
                options = options.imported(variables);
            }
            options
        }
    }

    fn pairs<'a>(pairs: impl Iterator<Item = (&'a str, String)>) -> Json {
        Json::Array(pairs.map(|(name, value)| json!([name, value])).collect())
    }

    /// An address of `text`, in the vectors' shape.
    fn found(address: &Address, text: &str) -> Json {
        json!({
            "line": address.line(),
            "role": address.role().name(),
            "tag": address.tag(),
            "attribute": address.attribute(),
            "written": &text[address.span()],
            "reference": address.reference(),
            "resolved": address.resolved(),
        })
    }

    /// A playlist read, in the vectors' shape.
    fn shown(playlist: &Playlist<'_>) -> Json {
        let tags: Vec<Json> = playlist
            .tags()
            .iter()
            .map(|tag| {
                let attributes = tag
                    .attributes()
                    .iter()
                    .map(|attribute| (attribute.name(), attribute.value().written()));
                json!({
                    "line": tag.line(),
                    "name": tag.name(),
                    "value": tag.value(),
                    "attributes": pairs(attributes),
                })
            })
            .collect();
        let addresses: Vec<Json> = playlist
            .addresses()
            .iter()
            .map(|address| found(address, playlist.text()))
            .collect();
        let skipped: Vec<Json> = playlist
            .skipped()
            .iter()
            .map(|skipped| json!({ "line": skipped.line(), "reason": skipped.reason().name() }))
            .collect();
        let variables = playlist
            .variables()
            .iter()
            .map(|(name, value)| (name, value.to_owned()));
        json!({
            "kind": playlist.kind().name(),
            "version": playlist.version().map(|version| version.to_string()),
            "tags": tags,
            "addresses": addresses,
            "skipped": skipped,
            "variables": pairs(variables),
        })
    }

    fn read_case(input: Json, case: &str) -> Json {
        let reading: Reading = serde_json::from_value(input).unwrap();
        assert!(
            reading.replace.is_none(),
            "{case}: `replace` is for rewrites"
        );
        let bytes = reading.bytes(case);
        match read(&bytes, &reading.options()) {
            Ok(playlist) => {
                let every = read_every(&bytes, &reading.options()).unwrap();
                for address in playlist.addresses() {
                    assert!(every.addresses().contains(address), "{case}: {address:?}");
                }
                json!({ "ok": shown(&playlist) })
            }
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    fn every_case(input: Json, case: &str) -> Json {
        let reading: Reading = serde_json::from_value(input).unwrap();
        let replace = reading.replace.clone().expect("the case names `replace`");
        let bytes = reading.bytes(case);
        let written = read_every(&bytes, &reading.options()).and_then(|every| {
            let addresses: Vec<Json> = every
                .addresses()
                .iter()
                .map(|address| found(address, every.text()))
                .collect();
            let written = every.rewrite(|address| replace.get(address.reference()).cloned())?;
            Ok(json!({ "addresses": addresses, "written": written }))
        });
        match written {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    fn rewrite_case(input: Json, case: &str) -> Json {
        let reading: Reading = serde_json::from_value(input).unwrap();
        let replace = reading.replace.clone().expect("a rewrite names `replace`");
        let bytes = reading.bytes(case);
        let options = reading.options();
        let playlist = match read(&bytes, &options) {
            Ok(playlist) => playlist,
            Err(error) => return json!({ "error": error.kind() }),
        };
        let written = match playlist.rewrite(|address| replace.get(address.reference()).cloned()) {
            Ok(written) => written,
            Err(error) => return json!({ "error": error.kind() }),
        };
        let again = read(written.as_bytes(), &options).unwrap();
        assert_eq!(
            again.addresses().len(),
            playlist.addresses().len(),
            "{case}"
        );
        for (before, after) in playlist.addresses().iter().zip(again.addresses()) {
            let wanted = replace
                .get(before.reference())
                .map_or_else(|| &playlist.text()[before.span()], String::as_str);
            assert_eq!(&written[after.span()], wanted, "{case}");
            assert_eq!(after.role(), before.role(), "{case}");
        }
        assert_eq!(again.tags().len(), playlist.tags().len(), "{case}");
        let reasons = |read: &Playlist<'_>| {
            read.skipped()
                .iter()
                .map(|skipped| (skipped.line(), skipped.reason()))
                .collect::<Vec<_>>()
        };
        assert_eq!(reasons(&again), reasons(&playlist), "{case}");
        json!({ "ok": written })
    }

    fn value_case(input: Json) -> Json {
        let typing: Typing = serde_json::from_value(input).unwrap();
        let Some(value) = Value::new(&typing.value) else {
            return json!({ "ok": null });
        };
        let enumerated = value.as_enumerated();
        let text = |read: Option<f64>| read.and(enumerated);
        let hex_bytes = value.as_hex_bytes().map(|bytes| hex(&bytes));
        json!({ "ok": {
            "quoted": value.as_quoted(),
            "list": value.as_list(),
            "enumerated": enumerated,
            "integer": value.as_integer().map(|integer| integer.to_string()),
            "hex": value.as_hex(),
            "hex_bytes": hex_bytes,
            "float": text(value.as_float()),
            "signed_float": text(value.as_signed_float()),
            "resolution": value
                .as_resolution()
                .map(|(width, height)| [width.to_string(), height.to_string()]),
        } })
    }

    fn answer(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("read") => read_case(input, case),
            Some("rewrite") => rewrite_case(input, case),
            Some("every") => every_case(input, case),
            Some("value") => value_case(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/hls"),
            "hls",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
