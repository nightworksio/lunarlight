//! A document read within bounds, as plain JSON.
//!
//! `ActivityPub`'s documents are JSON-LD, and no JSON-LD processor reads them
//! here: a document is read as the JSON it is written as, by the names
//! Activity Streams gives its members, once it names the Activity Streams
//! context. That is how most servers read one, and it needs no fetch of a
//! context and no expansion whose size a stranger chooses.
//!
//! A document is read whole by `lunarlight-json` before anything is taken
//! from it, so its size and its depth are bounded, and one in which an
//! object has a key twice is refused: two readers of it could each keep a
//! different one, and a check made here would hold of another document than
//! the one the next reader sees.

use lunarlight_http::MediaReading;
use lunarlight_json::{Document, Node, Options, Value};

use crate::Ids;
use crate::error::{Error, Kind};
use crate::media::{STREAMS, STREAMS_HTTP};

/// How much of a document is read: its bytes, and how deep its arrays and
/// objects nest.
///
/// By default 256 KiB, 32 deep: far past any actor's document, and small
/// enough that a request naming a hostile document costs its reader little.
/// A document is read whole before any of it is used, so the bytes bound
/// the time and the memory a reading takes.
pub type Limits = lunarlight_lines::Limits<{ 256 * 1024 }, 32>;

/// How a document that names no `@context` is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Context {
    /// It is refused: a document that names no context may be any JSON a
    /// server answers, and only one that names Activity Streams says it is
    /// written in its terms.
    #[default]
    Required,
    /// It is read as if it named Activity Streams, as Activity Streams 2.0
    /// asks of a document served as `application/activity+json`.
    Assumed,
}

/// What a document is read within: its [`Limits`], the [`Ids`] it and the
/// documents it names may have, how one without a context is read, and how
/// the media type a server answers it as is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rules {
    /// How much of a document is read.
    pub limits: Limits,
    /// What an id may be.
    pub ids: Ids,
    /// How a document that names no context is read.
    pub context: Context,
    /// How the `Content-Type` a document is answered with is read: strictly,
    /// as RFC 9110 writes one, unless a caller that has to take what some
    /// servers write asks for a lenient reading.
    pub media: MediaReading,
}

impl Rules {
    /// The default limits, HTTPS ids with no port, a context required, and
    /// a media type read strictly.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            limits: Limits::new(),
            ids: Ids::new(),
            context: Context::Required,
            media: MediaReading::Strict,
        }
    }
}

/// `body` read as a JSON object within `limits`, with no key written twice.
pub(crate) fn object(body: &[u8], limits: Limits) -> Result<Document<'_>, Error> {
    if body.len() > limits.most_bytes() {
        return Err(Kind::TooLarge.into());
    }
    let text = std::str::from_utf8(body).map_err(|_| Kind::NotJson)?;
    let options = Options::new().limits(
        lunarlight_json::Limits::default()
            .bytes(limits.most_bytes())
            .depth(limits.most_depth()),
    );
    // The text is no longer than the limit, which is checked above, so the
    // parser never finds it too long.
    let document =
        lunarlight_json::parse(text, &options).map_err(|error| match error.reason() {
            lunarlight_json::Kind::TooDeep { .. } => Kind::TooDeep,
            _ => Kind::NotJson,
        })?;
    if document.duplicates().next().is_some() {
        return Err(Kind::Repeated.into());
    }
    if !matches!(document.root().value(), Value::Object(_)) {
        return Err(Kind::NotObject.into());
    }
    Ok(document)
}

/// `body` read as an Activity Streams document within `rules`: an object
/// that names the Activity Streams context, or, where the rules assume it,
/// names none.
pub(crate) fn streams<'b>(body: &'b [u8], rules: &Rules) -> Result<Document<'b>, Error> {
    let document = object(body, rules.limits)?;
    let named = |node: Node<'_>| {
        node.as_str()
            .is_some_and(|context| [STREAMS, STREAMS_HTTP].contains(&context))
    };
    let root = document.root();
    let context = match root.get("@context".into()) {
        None => rules.context == Context::Assumed,
        Some(context) => match context.value() {
            Value::Array(contexts) => contexts.items().any(named),
            _ => named(context),
        },
    };
    if !context {
        return Err(Kind::Context.into());
    }
    Ok(document)
}

/// The member `key` of `node`: nothing where it is missing or `null`, as
/// JSON-LD reads a `null`.
pub(crate) fn member<'a>(node: Node<'a>, key: &str) -> Option<Node<'a>> {
    node.get(key.into())
        .filter(|found| !matches!(found.value(), Value::Null))
}

/// The text of the member `key` of `node`, where it has one.
///
/// # Errors
///
/// [`Kind::Shape`] where the member is there and not a string.
pub(crate) fn text<'a>(node: Node<'a>, key: &str) -> Result<Option<&'a str>, Error> {
    member(node, key)
        .map(|found| found.as_str().ok_or(Error::new(Kind::Shape)))
        .transpose()
}

/// The text of the member `key` of `node`, which it must have.
pub(crate) fn required<'a>(node: Node<'a>, key: &str) -> Result<&'a str, Error> {
    text(node, key)?.ok_or(Error::new(Kind::Missing))
}

/// The id `node` names: itself where it is a string, or its `id` where it
/// is an object that has one.
pub(crate) fn id_of(node: Node<'_>) -> Option<&str> {
    match node.value() {
        Value::String(id) => Some(id),
        Value::Object(object) => object.get("id").and_then(|id| id.as_str()),
        _ => None,
    }
}

/// The id the member `key` of `node` names, as [`id_of`] reads it.
///
/// # Errors
///
/// [`Kind::Shape`] where the member is there and names no id.
pub(crate) fn reference<'a>(node: Node<'a>, key: &str) -> Result<Option<&'a str>, Error> {
    member(node, key)
        .map(|found| id_of(found).ok_or(Error::new(Kind::Shape)))
        .transpose()
}

/// The largest count read: 2^53 - 1, the largest whole number every JSON
/// reader holds exactly, so that a reader in any language reads the count
/// the server wrote.
pub const MOST_COUNT: u64 = (1 << 53) - 1;

/// A count of the member `key` of `node`: a whole number from zero to
/// [`MOST_COUNT`].
pub(crate) fn count(node: Node<'_>, key: &str) -> Result<Option<u64>, Error> {
    member(node, key)
        .map(|found| match found.value() {
            Value::Number(raw) => raw
                .parse::<u64>()
                .ok()
                .filter(|count| *count <= MOST_COUNT)
                .ok_or(Error::new(Kind::Shape)),
            _ => Err(Error::new(Kind::Shape)),
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<(), &'static str> {
        streams(text.as_bytes(), &Rules::new())
            .map(drop)
            .map_err(|error| error.kind())
    }

    #[test]
    fn a_document_names_the_activity_streams_context_alone_or_among_others() {
        for named in [
            r#"{"@context":"https://www.w3.org/ns/activitystreams"}"#,
            r#"{"@context":"http://www.w3.org/ns/activitystreams"}"#,
            r#"{"@context":["https://www.w3.org/ns/activitystreams","https://w3id.org/security/v1",{"Key":"sec:Key"}]}"#,
            r#"{"@context":[{"@language":"und"},"https://www.w3.org/ns/activitystreams"]}"#,
        ] {
            assert_eq!(read(named), Ok(()), "{named}");
        }
        for unnamed in [
            r"{}",
            r#"{"@context":null}"#,
            r#"{"@context":"https://w3id.org/security/v1"}"#,
            r#"{"@context":["https://w3id.org/security/v1"]}"#,
            r#"{"@context":{"@vocab":"https://www.w3.org/ns/activitystreams"}}"#,
            r#"{"@context":"https://www.w3.org/ns/activitystreams#"}"#,
        ] {
            assert_eq!(read(unnamed), Err("context"), "{unnamed}");
        }
        let assumed = Rules {
            context: Context::Assumed,
            ..Rules::new()
        };
        assert!(streams(b"{}", &assumed).is_ok());
        assert_eq!(
            streams(br#"{"@context":"https://w3id.org/security/v1"}"#, &assumed)
                .map(drop)
                .map_err(|error| error.kind()),
            Err("context")
        );
    }

    #[test]
    fn a_document_is_one_json_object_within_its_bounds_with_each_key_once() {
        assert_eq!(read("[]"), Err("not_object"));
        assert_eq!(read("\"a\""), Err("not_object"));
        assert_eq!(read("{"), Err("not_json"));
        assert_eq!(read("{} {}"), Err("not_json"));
        assert_eq!(
            streams(b"{\"a\":\"\xff\"}", &Rules::new())
                .map(drop)
                .map_err(|e| e.kind()),
            Err("not_json")
        );
        assert_eq!(read(r#"{"a":1,"a":2}"#), Err("repeated"));
        assert_eq!(read(r#"{"b":{"a":1,"a":1}}"#), Err("repeated"));
        let narrow = Rules {
            limits: Limits::new().bytes(16).depth(2),
            ..Rules::new()
        };
        let kind = |text: &str| {
            object(text.as_bytes(), narrow.limits)
                .map(drop)
                .map_err(|error| error.kind())
        };
        assert_eq!(kind(r#"{"a":[1]}"#), Ok(()));
        assert_eq!(kind(r#"{"a":"01234567"}"#), Ok(()), "as long as is read");
        assert_eq!(kind(r#"{"a":[[1]]}"#), Err("too_deep"));
        assert_eq!(kind(r#"{"a":"0123456789"}"#), Err("too_large"));
        assert_eq!(kind(&format!("{:17}", "{}")), Err("too_large"));
        assert_eq!(Rules::default(), Rules::new());
        assert_eq!(Rules::new().limits, Limits::default());
    }

    #[test]
    fn a_member_is_read_as_its_type_and_null_is_none() {
        let document = object(
            br#"{"s":"x","n":null,"o":{"id":"y"},"bare":{},"a":[1],"c":3,"f":1.5,"neg":-1}"#,
            Limits::default(),
        )
        .unwrap();
        let root = document.root();
        assert_eq!(text(root, "s"), Ok(Some("x")));
        assert_eq!(text(root, "n"), Ok(None));
        assert_eq!(text(root, "gone"), Ok(None));
        assert_eq!(text(root, "a").map_err(|e| e.kind()), Err("shape"));
        assert_eq!(required(root, "s"), Ok("x"));
        assert_eq!(required(root, "n").map_err(|e| e.kind()), Err("missing"));
        assert_eq!(reference(root, "s"), Ok(Some("x")));
        assert_eq!(reference(root, "o"), Ok(Some("y")));
        assert_eq!(reference(root, "n"), Ok(None));
        assert_eq!(reference(root, "bare").map_err(|e| e.kind()), Err("shape"));
        assert_eq!(reference(root, "a").map_err(|e| e.kind()), Err("shape"));
        assert_eq!(count(root, "c"), Ok(Some(3)));
        assert_eq!(count(root, "gone"), Ok(None));
        for wrong in ["f", "neg", "s"] {
            assert_eq!(
                count(root, wrong).map_err(|e| e.kind()),
                Err("shape"),
                "{wrong}"
            );
        }
    }

    #[test]
    fn a_count_is_read_as_far_as_json_holds_a_whole_number_exactly() {
        let document = object(
            br#"{"most":9007199254740991,"past":9007199254740992,"far":18446744073709551616}"#,
            Limits::default(),
        )
        .unwrap();
        let root = document.root();
        assert_eq!(MOST_COUNT, 9_007_199_254_740_991);
        assert_eq!(count(root, "most"), Ok(Some(MOST_COUNT)));
        for past in ["past", "far"] {
            assert_eq!(
                count(root, past).map_err(|e| e.kind()),
                Err("shape"),
                "{past}"
            );
        }
    }
}
