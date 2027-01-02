use lunarlight_http::{Headers, UnansweredKind};
use lunarlight_secret::Secret;
use lunarlight_testkit::{ScriptedHttp, answered};
use serde_json::{Value, json};

use super::*;
use lunarlight_http::run;

fn tag(text: &str) -> Tag {
    text.parse::<Tag>().unwrap()
}

fn deepl() -> Api {
    Api::deepl()
        .key(Secret::new("test-key".to_owned()))
        .unwrap()
}

fn terms() -> Glossary {
    Glossary::new("Terms").dictionary(
        Dictionary::new(tag("en"), tag("de-AT"))
            .term("car", "Auto")
            .term("house", "Haus"),
    )
}

fn held() -> Value {
    json!({
        "glossary_id": "g-1", "name": "Terms",
        "dictionaries": [{ "source_lang": "EN", "target_lang": "DE", "entry_count": 2 }],
        "creation_time": "2026-12-22T10:00:00Z"
    })
}

fn response(status: u16, body: &Value) -> Response {
    Response::new(status, Headers::new(), body.to_string())
}

#[test]
fn a_glossary_is_sent_as_deepl_s_tsv() {
    let dictionary = Dictionary::new(tag("en"), tag("de")).term("a", "b");
    assert_eq!(dictionary.terms(), [("a".to_owned(), "b".to_owned())]);
    let body = terms().body(Service::DeepL).unwrap();
    assert_eq!(
        body,
        json!({ "name": "Terms", "dictionaries": [{
            "source_lang": "EN", "target_lang": "DE",
            "entries": "car\tAuto\nhouse\tHaus\n", "entries_format": "tsv"
        }]})
    );
}

#[test]
fn a_glossary_deepl_would_refuse_is_refused_first() {
    let one = || Dictionary::new(tag("en"), tag("de")).term("a", "b");
    let refused = [
        Glossary::new("").dictionary(one()),
        Glossary::new(" Terms").dictionary(one()),
        Glossary::new(&"n".repeat(MOST_TERM + 1)).dictionary(one()),
        Glossary::new("Terms"),
        Glossary::new("Terms").dictionary(Dictionary::new(tag("en"), tag("de"))),
        Glossary::new("Terms").dictionary(one().term("a", "c")),
        Glossary::new("Terms").dictionary(one().term("x\ty", "c")),
        Glossary::new("Terms").dictionary(one().term("x", "c\u{85}")),
        Glossary::new("Terms").dictionary(one().term("x", "")),
        Glossary::new("Terms")
            .dictionary(one())
            .dictionary(Dictionary::new(tag("en-GB"), tag("de-CH")).term("c", "d")),
    ];
    for glossary in refused {
        assert_eq!(
            glossary.body(Service::DeepL).unwrap_err().reason(),
            Kind::BadGlossary,
            "{glossary:?}"
        );
    }
    let both_ways = Glossary::new(&"n".repeat(MOST_TERM))
        .dictionary(one())
        .dictionary(Dictionary::new(tag("de"), tag("en")).term("b", "a"));
    assert!(both_ways.body(Service::DeepL).is_ok());
}

#[test]
fn a_glossary_holds_at_most_its_bytes_of_terms() {
    // Each entry is two terms of the most bytes, a tab and a line end.
    let entry = 2 * MOST_TERM + 2;
    let count = MOST_GLOSSARY / entry;
    let holding = |count: usize| {
        let mut dictionary = Dictionary::new(tag("en"), tag("de"));
        for index in 0..count {
            let source = format!("{index:08}{}", "a".repeat(MOST_TERM - 8));
            dictionary = dictionary.term(&source, &"b".repeat(MOST_TERM));
        }
        dictionary
    };
    let filled = |dictionary: Dictionary| Glossary::new("Big").dictionary(dictionary);
    assert!(filled(holding(count)).body(Service::DeepL).is_ok());
    assert_eq!(
        filled(holding(count + 1))
            .body(Service::DeepL)
            .unwrap_err()
            .reason(),
        Kind::BadGlossary
    );
    // What is left takes one entry more of exactly its bytes, and not a byte more.
    let left = MOST_GLOSSARY - count * entry;
    assert_eq!(left, 10);
    let at_most = filled(holding(count).term("abcd", "efgh"));
    assert!(at_most.body(Service::DeepL).is_ok());
    let over = filled(holding(count).term("abcd", "efghi"));
    assert_eq!(
        over.body(Service::DeepL).unwrap_err().reason(),
        Kind::BadGlossary
    );
}

#[test]
fn a_glossary_is_created_listed_and_deleted_through_any_client() {
    let create = deepl().create_glossary(&terms()).unwrap();
    assert_eq!(create.request().method, Method::Post);
    assert_eq!(
        create.request().most,
        Some(deepl().read_within().most_answer())
    );
    let http = ScriptedHttp::default().answering(
        Method::Post,
        "https://api.deepl.com/v3/glossaries",
        response(201, &held()),
    );
    let info = answered(run(create, &http)).unwrap().unwrap();
    assert_eq!((info.id(), info.name()), ("g-1", "Terms"));
    assert_eq!(info.created(), "2026-12-22T10:00:00Z");
    let [dictionary] = info.dictionaries() else {
        panic!("one dictionary");
    };
    assert_eq!(
        (dictionary.from(), dictionary.to(), dictionary.entries()),
        (Some(&tag("en")), Some(&tag("de")), 2)
    );
    http.finish().unwrap();

    let list = deepl().list_glossaries().unwrap();
    let listed = list
        .read(&response(
            200,
            &json!({ "glossaries": [held(), {
                "glossary_id": "g-2", "name": "Empty", "creation_time": "2026-12-22T11:00:00Z"
            }]}),
        ))
        .unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[1].dictionaries(), []);

    let delete = deepl().delete_glossary("g-1").unwrap();
    assert_eq!(
        delete.request().url.expose().as_str(),
        "https://api.deepl.com/v3/glossaries/g-1"
    );
    assert_eq!(delete.read(&Response::new(204, Headers::new(), "")), Ok(()));
    let missing = delete
        .read(&response(404, &json!({ "message": "Not found" })))
        .unwrap_err();
    assert_eq!(missing.reason(), Kind::NotFound);
}

#[test]
fn nothing_answering_is_the_flow_s_own_error() {
    let list = deepl().list_glossaries().unwrap();
    let http = ScriptedHttp::default().failing(
        Method::Get,
        "https://api.deepl.com/v3/glossaries",
        UnansweredKind::TimedOut,
    );
    let error = answered(run(list, &http)).unwrap().unwrap_err();
    assert_eq!(error.reason(), Kind::Unanswered(UnansweredKind::TimedOut));
    http.finish().unwrap();
}

#[test]
fn glossaries_are_managed_at_deepl_with_its_key_alone() {
    assert_eq!(
        Api::deepl().list_glossaries().unwrap_err().reason(),
        Kind::Unsupported
    );
    let azure = Api::azure().key(Secret::new("k".to_owned())).unwrap();
    assert_eq!(
        azure.list_glossaries().unwrap_err().reason(),
        Kind::Unsupported
    );
    assert_eq!(
        deepl().delete_glossary("a/b").unwrap_err().reason(),
        Kind::BadGlossary
    );
    assert_eq!(
        deepl()
            .create_glossary(&Glossary::new("Empty"))
            .unwrap_err()
            .reason(),
        Kind::BadGlossary
    );
}

#[test]
fn a_flow_starts_with_its_request() {
    let mut list = deepl().list_glossaries().unwrap();
    assert_eq!(list.start(), list.request().clone());
    let step = list
        .answer(response(200, &json!({ "glossaries": [] })))
        .unwrap();
    assert!(matches!(step, Step::Done(listed) if listed.is_empty()));
}
