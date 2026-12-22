//! `lunarlight_translate`'s readers take any answer of any service without
//! stopping the process.
//!
//! The first byte picks the service, whether the texts keep parts, and
//! whether they are translated with a glossary where the service takes
//! one; from 240 on it picks one of DeepL's glossary requests instead. The
//! second picks the status from those the services answer with. The third
//! picks a header the answer is read with: none, `Retry-After` or
//! `X-Metered-Usage`, whose value is the text up to the first newline; the
//! rest is the body.
//!
//! What is read is a translation of each text asked, each kept part in it
//! as the caller wrote it, and no longer than the answer and the kept
//! parts together; a translation is lost only where parts were kept. An
//! error is a refusal of what came back, never of what was asked: it has a
//! status where the service refused and none where its answer could not be
//! read, quotes what the limits allow and what withholding the cut adds,
//! and names a wait only where one cures it.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_http::{Headers, Response};
use lunarlight_locale::Tag;
use lunarlight_secret::Secret;
use lunarlight_translate::{Api, Dictionary, Error, Glossary, Kind, Limits, Text, Translate};

/// The statuses the second byte picks from.
const STATUSES: [u16; 16] = [
    200, 201, 204, 400, 401, 402, 403, 404, 408, 413, 429, 456, 500, 502, 503, 529,
];

/// The most characters an error quotes here, small so that a body passes
/// it.
const EXCERPT: usize = 40;

/// The most bytes of an answer read here, small so that a body passes it.
const ANSWER: usize = 1 << 12;

/// The parts the first text keeps.
const KEPT: [&str; 2] = ["{name}", "<b>"];

/// The headers the third byte picks from, beside none.
const HEADERS: [&str; 2] = ["Retry-After", "X-Metered-Usage"];

/// The kinds a refusal of what came back has.
const ANSWERED: [&str; 13] = [
    "too_many",
    "too_large",
    "unauthorized",
    "rate_limited",
    "quota",
    "overloaded",
    "unsupported_language",
    "not_found",
    "rejected",
    "server_error",
    "too_long",
    "too_deep",
    "malformed",
];

fn tag(text: &str) -> Tag {
    text.parse().unwrap()
}

fn secret() -> Secret<String> {
    Secret::new("test-key".to_owned())
}

fn limits() -> Limits {
    Limits::new().answer(ANSWER).depth(8).excerpt(EXCERPT)
}

fn api(pick: u8) -> Api {
    let api = match pick % 5 {
        0 => Api::deepl().key(secret()).unwrap(),
        1 => Api::google("my-project", "us-central1")
            .unwrap()
            .token(secret())
            .unwrap(),
        2 => Api::google_basic().key(secret()).unwrap(),
        3 => Api::azure()
            .key(secret())
            .unwrap()
            .region("westeurope")
            .unwrap(),
        _ => Api::libretranslate("http://localhost:5000")
            .unwrap()
            .key(secret())
            .unwrap(),
    };
    api.limits(limits())
}

/// The two texts asked, the first with its kept parts where `kept` is
/// true, translated with a glossary where `glossary` is.
fn translate(kept: bool, glossary: bool) -> Translate {
    let first = if kept {
        Text::new()
            .translate("Hello, ")
            .keep(KEPT[0])
            .translate(" & ")
            .keep(KEPT[1])
    } else {
        Text::from("Hello")
    };
    let translate = Translate::new(tag("de"))
        .unwrap()
        .from(tag("en"))
        .unwrap()
        .text(first)
        .text("Bye");
    if glossary {
        translate.glossary("terms").unwrap()
    } else {
        translate
    }
}

/// An error of what came back, as the head of this file says it is.
fn refusal(error: &Error, response: &Response) {
    let kind = error.kind();
    assert!(ANSWERED.contains(&kind), "{kind}");
    assert_eq!(error.status().is_some(), !response.succeeded(), "{error}");
    assert_eq!(error.most().is_some(), kind == "too_long", "{error}");
    assert_eq!(error.text(), None);
    // The cut is withheld again, which puts the marker in place of
    // a credential it holds, of one character at the least.
    if let Some(said) = error.said() {
        let most = EXCERPT.saturating_mul(1 + lunarlight_secret::REDACTED.chars().count());
        assert!(said.as_str().chars().count() <= most, "{said}");
    }
    if error.retry_after().is_some() {
        assert!(
            matches!(error.reason(), Kind::RateLimited | Kind::Overloaded),
            "{error}"
        );
    }
    let _ = (
        error.to_string(),
        format!("{error:?}"),
        error.reason().passes(),
    );
}

/// One of DeepL's glossary requests, read from `response`.
fn managed(pick: u8, response: &Response) {
    let api = api(0);
    let glossary = Glossary::new("Terms")
        .dictionary(Dictionary::new(tag("en"), tag("de")).term("car", "Auto"));
    let read = match pick % 3 {
        0 => api
            .create_glossary(&glossary)
            .unwrap()
            .read(response)
            .map(|held| vec![held]),
        1 => api.list_glossaries().unwrap().read(response),
        _ => api
            .delete_glossary("g-1")
            .unwrap()
            .read(response)
            .map(|()| Vec::new()),
    };
    match read {
        Ok(held) => {
            assert!(response.succeeded());
            for glossary in &held {
                let _ = (glossary.id(), glossary.name(), glossary.created());
                for dictionary in glossary.dictionaries() {
                    for language in [dictionary.from(), dictionary.to()].into_iter().flatten() {
                        assert!(language.language().is_some(), "{language:?}");
                    }
                    let _ = dictionary.entries();
                }
            }
        }
        Err(error) => refusal(&error, response),
    }
}

fuzz_target!(|data: &[u8]| {
    let [first, second, third, rest @ ..] = data else {
        return;
    };
    let status = STATUSES[usize::from(*second) % STATUSES.len()];
    // A response's headers are held as they arrived, as a client holds them.
    let (headers, body) = match HEADERS.get(usize::from(*third) % 3) {
        Some(name) => {
            let split = rest
                .iter()
                .position(|byte| *byte == b'\n')
                .unwrap_or(rest.len());
            let (value, body) = rest.split_at(split);
            let value = String::from_utf8_lossy(value).into_owned();
            let headers = Headers::received([(*name, value)]);
            (headers, body.get(1..).unwrap_or_default())
        }
        None => (Headers::new(), rest),
    };
    let response = Response::new(status, headers, body);
    if *first >= 240 {
        managed(*first, &response);
        return;
    }
    let api = api(*first);
    let kept = (*first / 5) % 2 == 1;
    let glossary = (*first / 10) % 2 == 1 && api.service().takes_glossary();
    let call = api.call(&translate(kept, glossary)).unwrap();
    match call.read(&response) {
        Ok(translated) => {
            assert!(response.succeeded());
            let [marked, plain] = translated.translations() else {
                panic!("two texts were asked: {translated:?}");
            };
            // A translation is what the service wrote with its markup read,
            // which is no longer than it, and each kept part in place of
            // the element it numbers, once.
            let most = body.len() + KEPT.iter().map(|part| part.len()).sum::<usize>();
            match marked.text() {
                Ok(text) => {
                    assert!(text.len() <= most, "{text}");
                    if kept {
                        assert!(KEPT.iter().all(|part| text.contains(*part)), "{text}");
                    }
                }
                Err(lost) => {
                    assert!(kept, "{lost}");
                    assert!(!lost.kind().is_empty());
                }
            }
            // A text that keeps nothing is sent as markup beside one that
            // does, and read back from it, and is lost only so.
            match plain.text() {
                Ok(text) => assert!(text.len() <= most, "{text}"),
                Err(lost) => assert!(kept, "{lost}"),
            }
            for translation in translated.translations() {
                if let Some(tag) = translation.detected() {
                    assert!(tag.language().is_some(), "{tag:?}");
                }
            }
            let _ = translated.billed();
        }
        Err(error) => refusal(&error, &response),
    }
});
