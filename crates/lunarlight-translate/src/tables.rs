//! The constants another implementation would hold itself to, written
//! into `tables.json`: every bound, every service with what one request to
//! it may carry, the name of every kind of error, with whether a wait may
//! cure it, and of lost translation, and the regions each language's
//! variants are read by. What a kind says is its message's, in the catalog.

use lunarlight_testkit::tables::Tables;
use serde_json::{Value, json};

use crate::{
    ANSWER_BYTES, AZURE_API, AZURE_VERSION, BRAZILIAN_PORTUGUESE, DEEPL_API, DEEPL_FREE_API,
    DEEPL_FREE_SUFFIX, DEPTH, EXCERPT, Formality, GOOGLE_API, GOOGLE_BASIC_API, Kind,
    LATIN_AMERICAN_SPANISH, MOST_DEPTH_SET, MOST_GLOSSARY, MOST_NAME, MOST_TAG, MOST_TERM,
    MarkupError, Service, US_ENGLISH,
};

#[test]
fn the_tables_are_the_constants() {
    let bound = |most: Option<usize>| most.map_or(Value::Null, Value::from);
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "AZURE_API": AZURE_API,
            "AZURE_VERSION": AZURE_VERSION,
            "BRAZILIAN_PORTUGUESE": BRAZILIAN_PORTUGUESE,
            "DEEPL_API": DEEPL_API,
            "DEEPL_FREE_API": DEEPL_FREE_API,
            "DEEPL_FREE_SUFFIX": DEEPL_FREE_SUFFIX,
            "FORMALITIES": Formality::ALL.map(Formality::name),
            "GOOGLE_API": GOOGLE_API,
            "GOOGLE_BASIC_API": GOOGLE_BASIC_API,
            "KINDS": lunarlight_testkit::every!(Kind:
                BadUrl, BadKey, BadProject, BadRegion, BadGlossary, BadLanguage, NoTexts,
                Unsupported, TooMany, TooLarge, Unauthorized, RateLimited, Quota, Overloaded,
                UnsupportedLanguage, NotFound, Rejected, ServerError, TooLong, TooDeep,
                Malformed, Unanswered(lunarlight_http::UnansweredKind::Unconnected),
            )
            .map(|kind| json!([kind.name(), kind.passes()])),
            "LATIN_AMERICAN_SPANISH": LATIN_AMERICAN_SPANISH,
            "LOST": MarkupError::ALL.map(MarkupError::kind),
            "LIMITS": {
                "answer_bytes": ANSWER_BYTES,
                "depth": DEPTH,
                "excerpt": EXCERPT,
            },
            "MOST_DEPTH_SET": MOST_DEPTH_SET,
            "MOST_GLOSSARY": MOST_GLOSSARY,
            "MOST_NAME": MOST_NAME,
            "MOST_TAG": MOST_TAG,
            "MOST_TERM": MOST_TERM,
            "SERVICES": Service::ALL.map(|service| {
                let bounds = service.bounds();
                json!({
                    "name": service.name(),
                    "texts": bound(bounds.most_texts()),
                    "characters": bound(bounds.most_characters()),
                    "text_characters": bound(bounds.most_text_characters()),
                    "bytes": bound(bounds.most_bytes()),
                    "context": service.takes_context(),
                    "glossary": service.takes_glossary(),
                    "formality": service.takes_formality(),
                })
            }),
            "US_ENGLISH": US_ENGLISH,
        }))
        .unwrap();
}
