use lunarlight_http::Headers;
use lunarlight_locale::Tag;
use lunarlight_secret::Secret;
use lunarlight_testkit::exchange::headers;

use super::*;
use crate::text::Text;

fn tag(text: &str) -> Tag {
    text.parse::<Tag>().unwrap()
}

fn key() -> Secret<String> {
    Secret::new("test-key".to_owned())
}

fn hello() -> Translate {
    Translate::new(tag("de")).unwrap().text(Text::from("Hello"))
}

fn sent(api: &Api, translate: &Translate, marked: bool) -> (Request, Value) {
    let items = translate
        .all_texts()
        .iter()
        .map(|_| item(api.service(), "Hello".to_owned()))
        .collect();
    let body = body(api, translate, items, marked);
    (request(api, translate, &body, marked), body)
}

fn url(request: &Request) -> String {
    request.url.expose().as_str().to_owned()
}

#[test]
fn an_item_is_azure_s_object_or_the_string_alone() {
    assert_eq!(item(Service::Azure, "a".to_owned()), json!({ "Text": "a" }));
    for service in [
        Service::DeepL,
        Service::Google,
        Service::GoogleBasic,
        Service::LibreTranslate,
    ] {
        assert_eq!(item(service, "a".to_owned()), json!("a"));
    }
}

#[test]
fn deepl_is_sent_its_key_under_its_own_scheme() {
    let api = Api::deepl().key(key()).unwrap();
    let translate = hello()
        .from(tag("en-GB"))
        .unwrap()
        .formality(Formality::Less)
        .glossary("g-1")
        .unwrap()
        .context("A sign");
    let (request, body) = sent(&api, &translate, true);
    assert_eq!(url(&request), "https://api.deepl.com/v2/translate");
    assert_eq!(
        body,
        json!({
            "text": ["Hello"], "target_lang": "DE", "source_lang": "EN",
            "show_billed_characters": true, "formality": "less", "glossary_id": "g-1",
            "context": "A sign", "tag_handling": "xml", "ignore_tags": ["x"]
        })
    );
    assert_eq!(
        headers(&request.headers),
        [
            "Content-Type: application/json",
            "Accept: application/json",
            "Authorization: DeepL-Auth-Key test-key"
        ]
    );
    assert_eq!(request.most, Some(api.read_within().most_answer()));
}

#[test]
fn a_request_with_no_setting_and_no_key_holds_neither() {
    let (request, body) = sent(&Api::deepl(), &hello(), false);
    assert_eq!(
        body,
        json!({ "text": ["Hello"], "target_lang": "DE", "show_billed_characters": true })
    );
    assert_eq!(
        headers(&request.headers),
        ["Content-Type: application/json", "Accept: application/json"]
    );
    assert!(!request.sealed);
    let (request, body) = sent(&Api::azure(), &hello(), false);
    assert_eq!(
        url(&request),
        "https://api.cognitive.microsofttranslator.com/translate?api-version=3.0&to=de"
    );
    assert_eq!(body, json!([{ "Text": "Hello" }]));
    let google = Api::google("p", "global").unwrap();
    let (_, body) = sent(&google, &hello().from(tag("en")).unwrap(), true);
    assert_eq!(
        body,
        json!({
            "contents": ["Hello"], "targetLanguageCode": "de",
            "sourceLanguageCode": "en", "mimeType": "text/html"
        })
    );
}

#[test]
fn google_is_sent_its_glossary_by_its_full_name() {
    let api = Api::google("p", "us-central1")
        .unwrap()
        .token(key())
        .unwrap();
    let translate = hello().glossary("terms").unwrap();
    let (request, body) = sent(&api, &translate, false);
    assert_eq!(
        url(&request),
        "https://translation.googleapis.com/v3/projects/p/locations/us-central1:translateText"
    );
    assert_eq!(
        body,
        json!({
            "contents": ["Hello"], "targetLanguageCode": "de", "mimeType": "text/plain",
            "glossaryConfig": { "glossary": "projects/p/locations/us-central1/glossaries/terms" }
        })
    );
    assert!(headers(&request.headers).contains(&"Authorization: Bearer test-key".to_owned()));
}

#[test]
fn google_s_basic_api_names_its_format_and_carries_its_key_in_a_header() {
    let api = Api::google_basic().key(key()).unwrap();
    let (request, body) = sent(&api, &hello().from(tag("en")).unwrap(), true);
    assert_eq!(url(&request), GOOGLE_BASIC);
    assert_eq!(
        body,
        json!({ "q": ["Hello"], "target": "de", "source": "en", "format": "html" })
    );
    assert!(headers(&request.headers).contains(&"x-goog-api-key: test-key".to_owned()));
    let (_, plain) = sent(&Api::google_basic(), &hello(), false);
    assert_eq!(
        plain,
        json!({ "q": ["Hello"], "target": "de", "format": "text" })
    );
}

const GOOGLE_BASIC: &str = "https://translation.googleapis.com/language/translate/v2";

#[test]
fn azure_names_its_languages_in_the_url_and_its_region_in_a_header() {
    let api = Api::azure()
        .region("westeurope")
        .unwrap()
        .key(key())
        .unwrap();
    let (request, body) = sent(&api, &hello().from(tag("en")).unwrap(), true);
    assert_eq!(
        url(&request),
        "https://api.cognitive.microsofttranslator.com/translate?api-version=3.0&to=de&from=en&textType=html"
    );
    assert_eq!(body, json!([{ "Text": "Hello" }]));
    assert_eq!(
        headers(&request.headers),
        [
            "Content-Type: application/json",
            "Accept: application/json",
            "Ocp-Apim-Subscription-Region: westeurope",
            "Ocp-Apim-Subscription-Key: test-key"
        ]
    );
}

#[test]
fn a_libretranslate_key_is_in_its_sealed_body() {
    let api = Api::libretranslate("http://localhost:5000")
        .unwrap()
        .key(key())
        .unwrap();
    let (request, body) = sent(&api, &hello(), false);
    assert_eq!(url(&request), "http://localhost:5000/translate");
    assert_eq!(body.get("api_key"), None);
    assert_eq!(
        serde_json::from_slice::<Value>(&request.body).unwrap(),
        json!({ "q": ["Hello"], "source": "auto", "target": "de", "format": "text", "api_key": "test-key" })
    );
    assert!(request.sealed);
    assert!(!format!("{request:?}").contains("test-key"));
    let open = Api::libretranslate("http://localhost:5000").unwrap();
    let (request, body) = sent(&open, &hello(), false);
    assert!(!request.sealed);
    assert_eq!(request.body, body.to_string().into_bytes());
}

#[test]
fn a_libretranslate_key_goes_to_the_hosts_it_is_bound_to_alone() {
    let bound = || {
        Secret::<String>::named("TRANSLATE_KEY", "test-key")
            .only_to(["translate.example"])
            .unwrap()
    };
    let at = |base: &str| {
        let api = Api::libretranslate(base).unwrap().key(bound()).unwrap();
        sent(&api, &hello(), false).0
    };
    assert_eq!(at("https://translate.example").misdirected(), None);
    let elsewhere = at("https://translate.other.example");
    let refused = elsewhere.misdirected().unwrap();
    assert_eq!(refused.secret(), Some("TRANSLATE_KEY"));
    assert_eq!(refused.host(), Some("translate.other.example"));
}

fn answered(
    api: &Api,
    body: &Value,
    headers: Headers,
    glossary: bool,
) -> Result<(Vec<Said>, Option<u64>), Error> {
    said(
        api,
        &Response::new(200, headers, body.to_string()),
        glossary,
    )
}

fn texts(said: &[Said]) -> Vec<(&str, Option<&str>, Option<u64>)> {
    said.iter()
        .map(|said| (said.text.as_str(), said.detected.as_deref(), said.billed))
        .collect()
}

#[test]
fn google_s_glossary_translations_are_read_where_a_glossary_was_sent() {
    let api = Api::google("p", "us-central1").unwrap();
    let body = json!({
        "translations": [{ "translatedText": "a", "detectedLanguageCode": "en" }],
        "glossaryTranslations": [{ "translatedText": "b" }]
    });
    let (plain, billed) = answered(&api, &body, Headers::new(), false).unwrap();
    assert_eq!(
        (texts(&plain), billed),
        (vec![("a", Some("en"), None)], None)
    );
    let (glossed, _) = answered(&api, &body, Headers::new(), true).unwrap();
    assert_eq!(texts(&glossed), [("b", None, None)]);
    let unwritten = json!({ "translations": [{ "translatedText": "a" }] });
    assert_eq!(
        answered(&api, &unwritten, Headers::new(), true)
            .unwrap_err()
            .reason(),
        Kind::Malformed
    );
    let basic = json!({ "data": { "translations": [
        { "translatedText": "c", "detectedSourceLanguage": "fr" }
    ]}});
    let (read, _) = answered(&Api::google_basic(), &basic, Headers::new(), false).unwrap();
    assert_eq!(texts(&read), [("c", Some("fr"), None)]);
}

#[test]
fn azure_s_usage_is_read_from_its_header() {
    let body = json!([
        { "detectedLanguage": { "language": "en", "score": 1.0 }, "translations": [{ "text": "a", "to": "de" }] },
        { "translations": [{ "text": "b", "to": "de" }, { "text": "c", "to": "fr" }] }
    ]);
    let metered = Headers::received([("X-Metered-Usage", " 12 ")]);
    let (read, billed) = answered(&Api::azure(), &body, metered, false).unwrap();
    assert_eq!(texts(&read), [("a", Some("en"), None), ("b", None, None)]);
    assert_eq!(billed, Some(12));
    let (_, none) = answered(&Api::azure(), &body, Headers::new(), false).unwrap();
    assert_eq!(none, None);
    let unreadable = Headers::received([("X-Metered-Usage", "many")]);
    let (_, none) = answered(&Api::azure(), &body, unreadable, false).unwrap();
    assert_eq!(none, None);
    let untranslated = json!([{ "translations": [] }]);
    assert_eq!(
        answered(&Api::azure(), &untranslated, Headers::new(), false)
            .unwrap_err()
            .reason(),
        Kind::Malformed
    );
}

#[test]
fn libretranslate_s_detected_languages_are_read_where_it_wrote_them() {
    let api = Api::libretranslate("http://localhost:5000").unwrap();
    let body = json!({
        "translatedText": ["a", "b"],
        "detectedLanguage": [{ "language": "en", "confidence": 90.0 }]
    });
    let (read, _) = answered(&api, &body, Headers::new(), false).unwrap();
    assert_eq!(texts(&read), [("a", Some("en"), None), ("b", None, None)]);
    let (read, _) = answered(
        &api,
        &json!({ "translatedText": ["a"] }),
        Headers::new(),
        false,
    )
    .unwrap();
    assert_eq!(texts(&read), [("a", None, None)]);
}

#[test]
fn deepl_s_billed_characters_are_each_text_s() {
    let body = json!({ "translations": [
        { "text": "a", "detected_source_language": "EN", "billed_characters": 1 }
    ]});
    let (read, billed) = answered(&Api::deepl(), &body, Headers::new(), false).unwrap();
    assert_eq!(
        (texts(&read), billed),
        (vec![("a", Some("EN"), Some(1))], None)
    );
    assert_eq!(Said::default().text, "");
}
