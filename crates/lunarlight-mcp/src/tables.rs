//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the revisions, the methods,
//! the codes, the headers, every bound, and each reason a thing is refused
//! for with the status it is answered with over HTTP.

use std::collections::BTreeMap;

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Limits, MOST_PLACES, Reason, Revision, http, method};

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    let names = |revisions: &[Revision]| -> Vec<&'static str> {
        revisions.iter().map(|revision| revision.name()).collect()
    };
    let batches: Vec<Revision> = Revision::ALL
        .into_iter()
        .filter(|revision| revision.batches())
        .collect();
    let reasons: BTreeMap<&str, Option<u16>> = Reason::ALL
        .into_iter()
        .map(|reason| (reason.name(), reason.status()))
        .collect();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "CODES": {
                "BUSY": method::BUSY,
                "HEADER_MISMATCH": method::HEADER_MISMATCH,
                "RESOURCE_NOT_FOUND": method::RESOURCE_NOT_FOUND,
                "UNSUPPORTED_VERSION": method::UNSUPPORTED_VERSION,
            },
            "HEADERS": {
                "EVENT_STREAM": http::EVENT_STREAM,
                "METHOD": http::METHOD_HEADER,
                "NAME": http::NAME_HEADER,
                "SESSION": http::SESSION_HEADER,
                "VERSION": http::VERSION_HEADER,
            },
            "LIMITS": {
                "batch": limits.most_batch(),
                "bytes": limits.most_bytes(),
                "depth": limits.most_depth(),
                "entries": limits.most_entries(),
                "events": limits.most_events(),
                "held": limits.most_held(),
                "name": limits.most_name(),
                "page": limits.most_page(),
                "pending": limits.most_pending(),
                "uri": limits.most_uri(),
            },
            "META": {
                "CLIENT_CAPABILITIES": method::CLIENT_CAPABILITIES,
                "PROTOCOL_VERSION": method::PROTOCOL_VERSION,
                "SERVER_INFO": method::SERVER_INFO,
            },
            "METHODS": {
                "CANCELLED": method::CANCELLED,
                "DISCOVER": method::DISCOVER,
                "INITIALIZE": method::INITIALIZE,
                "INITIALIZED": method::INITIALIZED,
                "PING": method::PING,
                "PROGRESS": method::PROGRESS,
                "PROMPTS_CHANGED": method::PROMPTS_CHANGED,
                "PROMPTS_GET": method::PROMPTS_GET,
                "PROMPTS_LIST": method::PROMPTS_LIST,
                "RESOURCES_CHANGED": method::RESOURCES_CHANGED,
                "RESOURCES_LIST": method::RESOURCES_LIST,
                "RESOURCES_READ": method::RESOURCES_READ,
                "TEMPLATES_LIST": method::TEMPLATES_LIST,
                "TOOLS_CALL": method::TOOLS_CALL,
                "TOOLS_CHANGED": method::TOOLS_CHANGED,
                "TOOLS_LIST": method::TOOLS_LIST,
            },
            "MOST_PLACES": MOST_PLACES,
            "MOST_SESSION_ID": http::MOST_SESSION_ID,
            "REASONS": reasons,
            "REVISIONS": {
                "ALL": names(&Revision::ALL),
                "ASSUMED": Revision::ASSUMED.name(),
                "BATCHES": names(&batches),
                "GREETED": Revision::GREETED.name(),
                "LATEST": Revision::LATEST.name(),
            },
        }))
        .unwrap();
}
