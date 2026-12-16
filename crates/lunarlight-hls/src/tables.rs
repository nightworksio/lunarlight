//! The bounds, the tags and the kinds the twins in other languages hold
//! themselves to, written into `tables.json` for their tests to read: each
//! tag this crate knows with its form, its kind of playlist and its
//! addresses, and each kind with what it says, so a playlist is read and
//! refused the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::tags::{self, Form, Group, INTERSTITIAL, KNOWN, PRELOAD};
use crate::value::MOST_DIGITS;
use crate::{Kind, Limits, PlaylistKind, Role, Skip};

/// The form's name, in `snake_case`.
const fn form(form: Form) -> &'static str {
    match form {
        Form::Bare => "bare",
        Form::Integer => "integer",
        Form::Enumerated => "enumerated",
        Form::Inf => "inf",
        Form::ByteRange => "byte_range",
        Form::Text => "text",
        Form::Attributes => "attributes",
    }
}

/// The group's name, in `snake_case`.
const fn group(group: Group) -> &'static str {
    match group {
        Group::Either => "either",
        Group::Media => "media",
        Group::Multivariant => "multivariant",
    }
}

#[test]
fn the_tables_are_the_constants() {
    let kinds = [
        Kind::TooLarge { limit: 0 },
        Kind::TooManyLines { limit: 0 },
        Kind::TooExpanded { limit: 0 },
        Kind::Encoding,
        Kind::ByteOrderMark,
        Kind::ControlCharacter,
        Kind::NotAPlaylist,
        Kind::BadTag,
        Kind::BadAttributes,
        Kind::RepeatedAttribute,
        Kind::RepeatedTag,
        Kind::MixedKinds,
        Kind::VariantWithoutAddress,
        Kind::UnquotedAddress,
        Kind::EmptyAddress,
        Kind::BadDefine,
        Kind::RepeatedVariable,
        Kind::UndefinedVariable,
        Kind::UnimportedVariable,
        Kind::MissingQueryParameter,
        Kind::BadQueryParameter,
        Kind::RelativeBase,
        Kind::BadReplacement,
    ]
    .map(|kind| json!([kind.name(), kind.to_string()]));
    let known: Vec<_> = KNOWN
        .iter()
        .map(|known| {
            json!([
                known.name,
                form(known.form),
                group(known.group),
                known.once,
                known.addresses,
            ])
        })
        .collect();
    let range = tags::known("EXT-X-DATERANGE").unwrap();
    let classes = json!({
        INTERSTITIAL: tags::addresses(range, Some(INTERSTITIAL)),
        PRELOAD: tags::addresses(range, Some(PRELOAD)),
    });
    let layout: Vec<_> = KNOWN
        .iter()
        .filter(|known| tags::knows_required(known.name, "REQ-VIDEO-LAYOUT"))
        .map(|known| known.name)
        .collect();
    let skips = [
        Skip::Blank,
        Skip::Comment,
        Skip::TagCase,
        Skip::UnknownTag,
        Skip::RequiredAttribute,
        Skip::SkippedVariant,
    ]
    .map(Skip::name);
    let kinds_of_playlist =
        [PlaylistKind::Media, PlaylistKind::Multivariant].map(PlaylistKind::name);
    let roles = [Role::Segment, Role::Variant, Role::Attribute].map(Role::name);
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "CLASSES": classes,
            "KINDS": kinds,
            "LIMITS": {
                "bytes": limits.most_bytes(),
                "lines": limits.most_lines(),
                "expanded": limits.most_expanded(),
            },
            "MOST_DIGITS": MOST_DIGITS,
            "PLAYLIST_KINDS": kinds_of_playlist,
            "REQUIRED": { "REQ-VIDEO-LAYOUT": layout },
            "ROLES": roles,
            "SKIPS": skips,
            "TAGS": known,
        }))
        .unwrap();
}
