//! The `cache-control/`, `entity-tag/` and `conditions/` cases:
//! what an answer says of being kept, and whether what is kept still
//! holds, as the head of `vectors.rs` describes them.

use std::time::Duration;

use lunarlight_http::Headers;
use lunarlight_http::caching::{CacheControl, CacheDirective};
use lunarlight_http::conditional::{Conditions, EntityTag, Revision, not_modified_keeps};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// A directive as a case writes it: its name, or its name and its seconds.
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Written {
    Word(String),
    Timed(String, u64),
}

/// The version a server holds, as a case writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Version {
    tag: Option<String>,
    modified: Option<i64>,
}

/// The answer to a vector below one of the four.
pub(crate) fn answer(case: &str, input: &Input) -> Json {
    let kind = case.rsplit_once('/').map(|(kind, _)| kind);
    match kind.expect("a case is below its kind") {
        "cache-control/write" => {
            let directives = input.directives.as_deref();
            let directives = directives.expect("the vector names directives");
            match CacheControl::new(directives.iter().map(Written::directive)) {
                Ok(kept) => json!({ "ok": kept.to_string() }),
                Err(refused) => json!({ "error": refused.kind() }),
            }
        }
        "cache-control/read" => {
            json!({ "ok": CacheControl::read(value(input)).map(|kept| kept.to_string()) })
        }
        "cache-control/unshared" => {
            let kept = CacheControl::read(value(input)).expect("the vector's value is one");
            json!({ "ok": kept.unshared().to_string() })
        }
        "entity-tag/read" => {
            let text = input.text.as_deref().expect("the vector names a text");
            let read = EntityTag::read(text);
            json!({ "ok": read.map(|tag| json!({ "weak": tag.is_weak(), "written": tag.to_string() })) })
        }
        "entity-tag/sha256" => {
            let digest = input
                .hex
                .as_deref()
                .and_then(lunarlight_encoding::decode_hex);
            let digest = digest.and_then(|digest| <[u8; 32]>::try_from(digest).ok());
            let made = EntityTag::of_sha256(&digest.expect("the vector writes a digest"));
            json!({ "ok": made.to_string() })
        }
        "conditions/weigh" => {
            let held = input.revision.as_ref().map(Version::revision);
            json!({ "ok": conditions(input).weigh(held.as_ref()).name() })
        }
        "conditions/part" => {
            let held = input.revision.as_ref().map(Version::revision);
            let held = held.expect("the vector names a version");
            json!({ "ok": conditions(input).lets_a_part_of(&held) })
        }
        "conditions/written" => {
            let held = input.revision.as_ref().map(Version::revision);
            json!({ "ok": held.expect("the vector names a version").write() })
        }
        "conditions/kept" => {
            let tagged = input
                .tagged
                .expect("the vector says whether there is a tag");
            let names = input.names.iter().flatten();
            let kept = names.filter(|name| not_modified_keeps(name, tagged));
            json!({ "ok": kept.collect::<Vec<_>>() })
        }
        other => panic!("{other} is no kind of case this runner knows"),
    }
}

/// The value a case reads.
fn value(input: &Input) -> &str {
    input.value.as_deref().expect("the vector names a value")
}

/// The conditions of the request a case writes.
fn conditions(input: &Input) -> Conditions {
    let headers = input.headers.clone().expect("the vector names headers");
    let method = input.method.as_deref().expect("the vector names a method");
    Conditions::read(method, &Headers::received(headers))
}

impl Written {
    /// The directive it writes.
    fn directive(&self) -> CacheDirective {
        let (name, seconds) = match self {
            Self::Word(name) => (name, 0),
            Self::Timed(name, seconds) => (name, *seconds),
        };
        let time = Duration::from_secs(seconds);
        let every = [
            CacheDirective::Public,
            CacheDirective::Private,
            CacheDirective::NoStore,
            CacheDirective::NoCache,
            CacheDirective::NoTransform,
            CacheDirective::MustRevalidate,
            CacheDirective::ProxyRevalidate,
            CacheDirective::MustUnderstand,
            CacheDirective::Immutable,
            CacheDirective::MaxAge(time),
            CacheDirective::SharedMaxAge(time),
            CacheDirective::StaleWhileRevalidate(time),
            CacheDirective::StaleIfError(time),
        ];
        let found = every.into_iter().find(|one| one.name() == name.as_str());
        found.unwrap_or_else(|| panic!("{name} is no directive"))
    }
}

impl Version {
    /// The version it writes.
    fn revision(&self) -> Revision {
        let held = match self.tag.as_deref() {
            Some(tag) => {
                let tag = EntityTag::read(tag).expect("the vector writes a tag");
                Revision::new().tagged(tag)
            }
            None => Revision::new(),
        };
        match self.modified {
            Some(second) => {
                let at = jiff::Timestamp::from_second(second).expect("a second a vector holds");
                held.modified(at).expect("the vector's version is dated")
            }
            None => held,
        }
    }
}
