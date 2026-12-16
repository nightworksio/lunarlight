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

/// Every variant of the enum `$kind`, in the order listed, each with the
/// fields it is given. The list is matched too, with no wildcard, so a
/// variant added to the enum fails to build here until it has its place in
/// the table, where the twins would otherwise never learn of it.
macro_rules! every {
    ($kind:ident: $($variant:ident $({ $($field:ident: $value:expr),* })?),+ $(,)?) => {{
        fn listed(kind: $kind) -> $kind {
            match kind {
                $($kind::$variant { .. })|+ => kind,
            }
        }
        [$($kind::$variant $({ $($field: $value),* })?),+].map(listed)
    }};
}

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
    let kinds = every!(Kind:
        TooLarge { limit: 0 },
        TooManyLines { limit: 0 },
        TooExpanded { limit: 0 },
        Encoding,
        ByteOrderMark,
        ControlCharacter,
        NotAPlaylist,
        BadTag,
        BadAttributes,
        RepeatedAttribute,
        RepeatedTag,
        MixedKinds,
        VariantWithoutAddress,
        UnquotedAddress,
        EmptyAddress,
        BadDefine,
        RepeatedVariable,
        UndefinedVariable,
        UnimportedVariable,
        MissingQueryParameter,
        BadQueryParameter,
        RelativeBase,
        BadReplacement,
    )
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
    let skips = every!(Skip:
        Blank,
        Comment,
        TagCase,
        UnknownTag,
        RequiredAttribute,
        SkippedVariant,
    )
    .map(Skip::name);
    let kinds_of_playlist = every!(PlaylistKind: Media, Multivariant).map(PlaylistKind::name);
    let roles = every!(Role: Segment, Variant, Attribute).map(Role::name);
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
