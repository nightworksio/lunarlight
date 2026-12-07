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
//!   "skipped", "variables" } }`: `kind` is `media` or `multivariant`;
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
//! - `resolve/…`: `input` is `{ "base", "reference" }`. `expect` is
//!   `{ "ok": <the address resolved> }`, or `{ "ok": null }` where the base
//!   has no scheme.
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
//!
//! An error is its kind: `too_large`, `too_many_lines`, `too_expanded`,
//! `encoding`, `byte_order_mark`, `control_character`, `not_a_playlist`,
//! `bad_tag`, `bad_attributes`, `repeated_attribute`, `repeated_tag`,
//! `mixed_kinds`, `variant_without_address`, `unquoted_address`,
//! `empty_address`, `bad_define`, `repeated_variable`,
//! `undefined_variable`, `unimported_variable`, `missing_query_parameter`,
//! `bad_query_parameter`, `relative_base` or `bad_replacement`.
//!
//! The cases of `read/rfc8216/` are the examples of RFC 8216 §8, those of
//! `read/rfc8216bis/` the examples of the second edition's §9 that the
//! first does not have, and those of `resolve/rfc3986/` the examples of RFC
//! 3986 §5.4; each case names its section.
//!
//! # Every rewrite reads back
//!
//! An implementation reads back every text a `rewrite/` case writes, and
//! its addresses are those the case replaced, in their places.

#[cfg(test)]
mod directory {
    //! `vectors/hls/`, read when the test runs.

    /// Every vector of `vectors/hls/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/hls");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;
    use std::fmt::Write as _;

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use lunarlight_hls::{Limits, Options, Playlist, Value, Variables, read, resolve};
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::directory;

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Json,
        expect: Json,
    }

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
    struct Resolving {
        base: String,
        reference: String,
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
                (None, Some(encoded)) => STANDARD.decode(encoded).unwrap(),
                _ => panic!("{case}: give `playlist` or `playlist_base64`"),
            }
        }

        fn options(&self) -> Options {
            let mut options = Options::new();
            if let Some(bounds) = self.limits {
                options = options.limits(Limits::new(bounds.bytes, bounds.lines, bounds.expanded));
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
            .map(|address| {
                json!({
                    "line": address.line(),
                    "role": address.role().name(),
                    "tag": address.tag(),
                    "attribute": address.attribute(),
                    "written": &playlist.text()[address.span()],
                    "reference": address.reference(),
                    "resolved": address.resolved(),
                })
            })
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
            Ok(playlist) => json!({ "ok": shown(&playlist) }),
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

    fn resolve_case(input: Json) -> Json {
        let resolving: Resolving = serde_json::from_value(input).unwrap();
        json!({ "ok": resolve(&resolving.base, &resolving.reference) })
    }

    fn value_case(input: Json) -> Json {
        let typing: Typing = serde_json::from_value(input).unwrap();
        let Some(value) = Value::new(&typing.value) else {
            return json!({ "ok": null });
        };
        let enumerated = value.as_enumerated();
        let text = |read: Option<f64>| read.and(enumerated);
        let hex_bytes = value.as_hex_bytes().map(|bytes| {
            bytes.iter().fold(String::new(), |mut hex, byte| {
                write!(hex, "{byte:02x}").unwrap();
                hex
            })
        });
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
            Some("resolve") => resolve_case(input),
            Some("value") => value_case(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = directory::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "hls");
            assert_eq!(vector.case, path);
            let answer = answer(&vector.case, vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}
