//! HLS playlists: one read within limits, every address in it found and
//! resolved, and the playlist written again with addresses replaced and
//! every other byte as it was.
//!
//! What a playlist is read with is written as JSON:
//!
//! ```text
//! { "address": "https://media.example/show/main.m3u8", "imported": [["cdn", "https://…"]],
//!   "limits": { "bytes": 1048576, "lines": 20000, "expanded": 1048576 } }
//! ```
//!
//! `address` is where the playlist was fetched from, which every relative
//! address in it is resolved against, a text plain or in pieces, as one that
//! is signed carries a credential, which is a secret handle; `imported` the
//! variables of the multivariant playlist it was reached from; and `limits`
//! those that are not the reader's own. Each may be left out.
//!
//! A playlist is read as `{ "kind", "version", "tags", "addresses",
//! "skipped", "variables" }`, whose members are:
//!
//! - `kind`, `media`, `multivariant` or `either` where no line decides, and
//!   `version`, the digits of its `EXT-X-VERSION` or `null`;
//! - each tag, `{ "line", "name", "value", "attributes" }`, its value as it
//!   is written or `null`, and its attributes as `[name, value]`, each value
//!   with its variables replaced, and its quotes where it is quoted;
//! - each address, `{ "line", "role", "tag", "attribute", "written",
//!   "reference", "resolved" }`: its role `segment`, `variant` or
//!   `attribute`, the bytes a rewrite replaces, the same with its variables
//!   replaced, and the address resolved, or `null` where there is nothing to
//!   resolve it against;
//! - each line that was skipped, `{ "line", "reason" }`;
//! - each variable it defines, as `[name, value]`.
//!
//! Every address a player might find, in a text that need not be a playlist,
//! is read as the list of them, each of the shape above. One that is the
//! whole value of a tag is of the role `attribute`, with its `tag` and no
//! `attribute`; and one with no quotes around it is replaced by one in them.
//!
//! The addresses are the playlist's own words, resolved, so a signed one is
//! answered with its signature: a host logs none of them.
//!
//! A refusal is a [`Failure`] of the reader's kind, such as `not_a_playlist`
//! or `bad_replacement`, with the `line` it is about and the byte it is `at`
//! in its detail, and nothing of the playlist.

use lunarlight_encoding::encode_hex;
use lunarlight_hls::{Address, Error, Limits, Options, Playlist, Value as Typed, Variables};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, read as request, written};
use crate::given::never_null;
use crate::object::{Object, read_object};
use crate::secret::{Secret, Written, text};

/// What a playlist is read with, as a host writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    #[serde(default, deserialize_with = "never_null")]
    address: Option<Written>,
    #[serde(default, deserialize_with = "never_null")]
    imported: Option<Vec<(String, String)>>,
    #[serde(default, deserialize_with = "never_null")]
    limits: Option<Object<Bounds>>,
}

/// The limits that are not the reader's own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bounds {
    #[serde(default, deserialize_with = "never_null")]
    bytes: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    lines: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    expanded: Option<usize>,
}

/// The playlist `bytes` are, read with what `options` writes, the secret of
/// its address the one at its place in `secrets`, as JSON of the shape
/// above.
///
/// # Errors
///
/// A [`Failure`] of the reader's kind where it is no playlist it reads, and
/// of kind `request` where `options` is not JSON of its shape, names a
/// secret it was not handed, or imports what is no variable.
pub fn read(bytes: &[u8], options: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let options = self::options(options, secrets)?;
    let playlist = lunarlight_hls::read(bytes, &options).map_err(|refused| unread(&refused))?;
    Ok(written(&shown(&playlist)))
}

/// The playlist `bytes` are, read as [`read`] reads it, written again with
/// its addresses replaced: `replace` is a JSON list with an entry for each
/// address [`read`] answers, in their order, `null` for one that is kept as
/// it is written, and otherwise the new one, a text plain or in pieces.
///
/// # Errors
///
/// As [`read`], and a [`Failure`] of kind `bad_replacement` where a new
/// address would not read back as itself, of kind `too_large` where the
/// text would be longer than what is read, and of kind `request` where
/// `replace` is no such list or not as long as the addresses are many.
pub fn rewrite(
    bytes: &[u8],
    options: &str,
    replace: &str,
    secrets: &[&Secret],
) -> Result<String, Failure> {
    let options = self::options(options, secrets)?;
    let new = replacing(replace, secrets)?;
    let playlist = lunarlight_hls::read(bytes, &options).map_err(|refused| unread(&refused))?;
    let mut new = one_each(new, playlist.addresses())?;
    playlist
        .rewrite(|_| new.next().flatten())
        .map_err(|refused| unread(&refused))
}

/// Every address a player might find in `bytes`, whether or not they are a
/// playlist, found with what `options` writes, as a JSON list of addresses
/// of the shape above.
///
/// # Errors
///
/// As [`read`], of the reader's kinds only for what bounds the work, and for
/// bytes that are not UTF-8.
pub fn every(bytes: &[u8], options: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let options = self::options(options, secrets)?;
    let every = lunarlight_hls::read_every(bytes, &options).map_err(|refused| unread(&refused))?;
    let addresses = every.addresses().iter();
    let shown = addresses.map(|address| found(address, every.text()));
    Ok(written(&Value::Array(shown.collect())))
}

/// The same text written again with the addresses [`every`] answers
/// replaced, `replace` a list as [`rewrite`] takes one.
///
/// # Errors
///
/// As [`every`] and [`rewrite`].
pub fn rewrite_every(
    bytes: &[u8],
    options: &str,
    replace: &str,
    secrets: &[&Secret],
) -> Result<String, Failure> {
    let options = self::options(options, secrets)?;
    let new = replacing(replace, secrets)?;
    let every = lunarlight_hls::read_every(bytes, &options).map_err(|refused| unread(&refused))?;
    let mut new = one_each(new, every.addresses())?;
    every
        .rewrite(|_| new.next().flatten())
        .map_err(|refused| unread(&refused))
}

/// The new addresses `replace` writes, none for each that is kept.
fn replacing(replace: &str, secrets: &[&Secret]) -> Result<Vec<Option<String>>, Failure> {
    let given: Vec<Option<Written>> = request(replace)?;
    let mut replacing = Vec::with_capacity(given.len());
    for new in given {
        let new = new.map(|new| text(new, secrets)).transpose()?;
        replacing.push(new.map(|new| new.expose().as_str().to_owned()));
    }
    Ok(replacing)
}

/// `new` handed out one for each of `addresses`, which a rewrite asks about
/// once, in the order they are written; or a refusal where they are not as
/// many.
fn one_each(
    new: Vec<Option<String>>,
    addresses: &[Address],
) -> Result<impl Iterator<Item = Option<String>> + use<>, Failure> {
    if new.len() == addresses.len() {
        return Ok(new.into_iter());
    }
    Err(Failure::new(
        Failure::REQUEST,
        format_args!(
            "the playlist has {} addresses, and {} are replaced or kept",
            addresses.len(),
            new.len()
        ),
    ))
}

/// The attribute's value `written` writes, by each type it reads as:
/// `{ "quoted", "list", "enumerated", "integer", "hex", "hex_bytes",
/// "float", "signed_float", "resolution" }`, each `null` where it is not of
/// that type, and `null` as a whole where it is no attribute's value.
///
/// An integer is its digits, a float the text that writes it, the bytes of a
/// hexadecimal sequence small hexadecimal, and a resolution its width and its
/// height.
#[must_use]
pub fn value(value: &str) -> String {
    let Some(value) = Typed::new(value) else {
        return written(&Value::Null);
    };
    let enumerated = value.as_enumerated();
    let text = |read: Option<f64>| read.and(enumerated);
    written(&json!({
        "quoted": value.as_quoted(),
        "list": value.as_list(),
        "enumerated": enumerated,
        "integer": value.as_integer().map(|integer| integer.to_string()),
        "hex": value.as_hex(),
        "hex_bytes": value.as_hex_bytes().map(|bytes| encode_hex(&bytes)),
        "float": text(value.as_float()),
        "signed_float": text(value.as_signed_float()),
        "resolution": value
            .as_resolution()
            .map(|(width, height)| [width.to_string(), height.to_string()]),
    }))
}

/// The options `options` writes.
fn options(options: &str, secrets: &[&Secret]) -> Result<Options, Failure> {
    let given: Given = read_object(options)?;
    let mut options = Options::new();
    if let Some(Object(bounds)) = given.limits {
        let own = Limits::new();
        let limits = own
            .bytes(bounds.bytes.unwrap_or(own.most_bytes()))
            .lines(bounds.lines.unwrap_or(own.most_lines()))
            .expanded(bounds.expanded.unwrap_or(own.most_expanded()));
        options = options.limits(limits);
    }
    if let Some(address) = given.address {
        options = options.address(text(address, secrets)?);
    }
    if let Some(imported) = given.imported {
        let variables = imported
            .iter()
            .try_fold(Variables::new(), |held, (name, value)| {
                held.with(name, value)
            })
            .ok_or_else(|| {
                Failure::new(
                    Failure::REQUEST,
                    "what is imported is no list of variables, each named once",
                )
            })?;
        options = options.imported(variables);
    }
    Ok(options)
}

/// A refusal of the reader's, as a host is told it.
fn unread(refused: &Error) -> Failure {
    Failure::new(refused.kind(), refused)
        .with("line", refused.line())
        .with("at", refused.at())
}

/// An address of `text` as a host is shown it.
fn found(address: &Address, text: &str) -> Value {
    json!({
        "line": address.line(),
        "role": address.role().name(),
        "tag": address.tag(),
        "attribute": address.attribute(),
        "written": text.get(address.span()),
        "reference": address.reference(),
        "resolved": address.resolved(),
    })
}

/// The playlist as a host is shown it.
fn shown(playlist: &Playlist<'_>) -> Value {
    let tags = playlist.tags().iter().map(|tag| {
        let attributes = tag
            .attributes()
            .iter()
            .map(|attribute| json!([attribute.name(), attribute.value().written()]));
        json!({
            "line": tag.line(),
            "name": tag.name(),
            "value": tag.value(),
            "attributes": Value::Array(attributes.collect()),
        })
    });
    let addresses = playlist
        .addresses()
        .iter()
        .map(|address| found(address, playlist.text()));
    let skipped = playlist
        .skipped()
        .iter()
        .map(|skipped| json!({ "line": skipped.line(), "reason": skipped.reason().name() }));
    let variables = playlist
        .variables()
        .iter()
        .map(|(name, value)| json!([name, value]));
    json!({
        "kind": playlist.kind().name(),
        "version": playlist.version().map(|version| version.to_string()),
        "tags": Value::Array(tags.collect()),
        "addresses": Value::Array(addresses.collect()),
        "skipped": Value::Array(skipped.collect()),
        "variables": Value::Array(variables.collect()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEDIA: &[u8] =
        b"#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key\"\n#EXTINF:6,\nseg.ts\n#EXTINF:6,\n?part=2\n";

    /// Where each address of [`MEDIA`] leads, read with `options`.
    fn resolved(options: &Value, secrets: &[&Secret]) -> Vec<Value> {
        let read = read(MEDIA, &options.to_string(), secrets).unwrap();
        let read: Value = serde_json::from_str(&read).unwrap();
        let addresses = read["addresses"].as_array().unwrap();
        addresses
            .iter()
            .map(|address| address["resolved"].clone())
            .collect()
    }

    #[test]
    fn an_address_that_carries_a_secret_is_lent_it() {
        let user = Secret::new(b"user:hunter2", None);
        let options = json!({ "address": [
            { "plain": "https://" }, { "secret": 0 }, { "plain": "@media.example/a/main.m3u8" },
        ] });
        assert_eq!(
            resolved(&options, &[&user]),
            [
                "https://user:hunter2@media.example/a/key",
                "https://user:hunter2@media.example/a/seg.ts",
                "https://user:hunter2@media.example/a/main.m3u8?part=2",
            ]
        );
        assert_eq!(
            resolved(&json!({}), &[]),
            [Value::Null, Value::Null, Value::Null]
        );
        let unhanded = read(MEDIA, &options.to_string(), &[]).unwrap_err();
        assert_eq!(unhanded.kind, "request");
    }

    #[test]
    fn each_address_is_replaced_by_the_entry_at_its_place() {
        let token = Secret::new(b"hush", None);
        let replace = json!([
            null, "app://seg", [{ "plain": "app://part?token=" }, { "secret": 0 }],
        ]);
        let rewritten = rewrite(MEDIA, "{}", &replace.to_string(), &[&token]);
        assert_eq!(
            rewritten.as_deref(),
            Ok(
                "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key\"\n#EXTINF:6,\napp://seg\n#EXTINF:6,\napp://part?token=hush\n"
            )
        );
    }

    #[test]
    fn a_rewrite_names_every_address_and_no_more() {
        for (replace, many) in [
            ("[]", 0),
            ("[null, null]", 2),
            ("[null, null, null, null]", 4),
        ] {
            let refused = rewrite(MEDIA, "{}", replace, &[]).unwrap_err();
            assert_eq!(refused.kind, "request");
            assert_eq!(
                refused.message,
                format!("the playlist has 3 addresses, and {many} are replaced or kept")
            );
        }
        assert_eq!(rewrite(MEDIA, "{}", "{}", &[]).unwrap_err().kind, "request");
        let unhanded = r#"[null, null, [{ "secret": 0 }]]"#;
        assert_eq!(
            rewrite(MEDIA, "{}", unhanded, &[]).unwrap_err().kind,
            "request"
        );
    }

    #[test]
    fn every_address_of_what_is_no_playlist_is_replaced_by_the_entry_at_its_place() {
        const TEXT: &[u8] = b"#EXT-X-NEW:uri=\"new\"\nseg.ts\n";
        let token = Secret::new(b"hush", None);
        let options = r#"{ "address": [{ "plain": "https://a.example/?t=" }, { "secret": 0 }] }"#;
        let found: Value = serde_json::from_str(&every(TEXT, options, &[&token]).unwrap()).unwrap();
        assert_eq!(
            found,
            json!([
                {
                    "line": 1, "role": "attribute", "tag": "EXT-X-NEW", "attribute": "URI",
                    "written": "new", "reference": "new", "resolved": "https://a.example/new",
                },
                {
                    "line": 2, "role": "segment", "tag": null, "attribute": null,
                    "written": "seg.ts", "reference": "seg.ts",
                    "resolved": "https://a.example/seg.ts",
                },
            ])
        );
        let replace = r#"[[{ "plain": "app://new?t=" }, { "secret": 0 }], null]"#;
        assert_eq!(
            rewrite_every(TEXT, "{}", replace, &[&token]).as_deref(),
            Ok("#EXT-X-NEW:uri=\"app://new?t=hush\"\nseg.ts\n")
        );
        let few = rewrite_every(TEXT, "{}", "[null]", &[]).unwrap_err();
        assert_eq!(few.kind, "request");
        let bad = rewrite_every(TEXT, "{}", r##"[null, "#"]"##, &[]).unwrap_err();
        assert_eq!(
            (bad.kind, &bad.detail["line"]),
            ("bad_replacement", &json!(2))
        );
        for refused in [
            every(b"\xff", "{}", &[]),
            rewrite_every(b"\xff", "{}", "[]", &[]),
        ] {
            assert_eq!(refused.unwrap_err().kind, "encoding");
        }
        assert_eq!(every(TEXT, "[]", &[]).unwrap_err().kind, "request");
    }

    #[test]
    fn a_refusal_says_where_and_nothing_of_the_playlist() {
        let refused = rewrite(MEDIA, "{}", r##"[null, "#hush", null]"##, &[]).unwrap_err();
        assert_eq!(refused.kind, "bad_replacement");
        assert_eq!(
            (&refused.detail["line"], &refused.detail["at"]),
            (&json!(4), &json!(55))
        );
        assert!(!refused.message.contains("hush"));
        assert_eq!(read(b"hush", "{}", &[]).unwrap_err().kind, "not_a_playlist");
    }

    #[test]
    fn a_limit_left_out_is_the_readers_own() {
        for (limits, kind) in [
            (json!({ "bytes": 8 }), "too_large"),
            (json!({ "lines": 2 }), "too_many_lines"),
        ] {
            let options = json!({ "limits": limits }).to_string();
            assert_eq!(read(MEDIA, &options, &[]).unwrap_err().kind, kind);
        }
        let expanding = b"#EXTM3U\n#EXT-X-DEFINE:NAME=\"a\",VALUE=\"long\"\n{$a}.ts\n";
        let options = |most: usize| json!({ "limits": { "expanded": most } }).to_string();
        assert!(read(expanding, &options(4), &[]).is_ok());
        assert_eq!(
            read(expanding, &options(3), &[]).unwrap_err().kind,
            "too_expanded"
        );
    }

    #[test]
    fn options_that_cannot_be_read_are_the_callers_mistake() {
        for options in [
            "[]",
            r#"{ "more": 1 }"#,
            r#"{ "limits": { "pages": 1 } }"#,
            r#"{ "limits": { "bytes": -1 } }"#,
            r#"{ "limits": [1, 1, 1] }"#,
            r#"{ "imported": [["a", "1"], ["a", "2"]] }"#,
            r#"{ "imported": [["a b", "1"]] }"#,
        ] {
            assert_eq!(read(MEDIA, options, &[]).unwrap_err().kind, "request");
        }
    }
}
