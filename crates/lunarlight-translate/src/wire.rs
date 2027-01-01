//! What each service is sent, and the shape of what it answers.
//!
//! - DeepL: `POST <base>/v2/translate`, the texts in `text`, the billed
//!   characters asked for by `show_billed_characters`.
//! - Google, Advanced: `POST <base>/projects/<project>/locations/<location>:translateText`,
//!   the texts in `contents`, a glossary by its full name in
//!   `glossaryConfig`, whose translations are read from
//!   `glossaryTranslations`.
//! - Google, Basic: `POST <base>`, the texts in `q`, its `format` always
//!   named, since it reads HTML where none is.
//! - Azure: `POST <base>/translate?api-version=3.0&to=…`, the texts as
//!   `[{"Text": …}]`, the characters billed in `X-metered-usage`.
//! - LibreTranslate: `POST <base>/translate`, the texts in `q`, `source`
//!   `auto` where none is named, and the key in `api_key`.

use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::SecretText;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::api::{AZURE_VERSION, Api, Carried, Service};
use crate::error::{Error, Kind};
use crate::language::{Way, code};
use crate::read::answer;
use crate::text::{Formality, Translate};

/// The markup DeepL keeps a part by, which it is told not to translate.
const DEEPL_KEPT: &str = "x";

/// The body asking `api` to translate `items`, the texts as each service
/// lists them, with the settings of `translate`; `marked` where the texts
/// are markup. It holds no credential: [`written`] writes one into it.
pub(crate) fn body(api: &Api, translate: &Translate, items: Vec<Value>, marked: bool) -> Value {
    let service = api.service();
    let to = code(service, translate.target(), Way::To);
    let from = translate
        .source()
        .map(|from| code(service, from, Way::From));
    let mut fields = Map::new();
    let mut set = |name: &str, value: Value| {
        fields.insert(name.to_owned(), value);
    };
    match service {
        Service::DeepL => {
            set("text", Value::Array(items));
            set("target_lang", to.into());
            if let Some(from) = from {
                set("source_lang", from.into());
            }
            set("show_billed_characters", true.into());
            if translate.at_formality() != Formality::Default {
                set("formality", translate.at_formality().name().into());
            }
            if let Some(glossary) = translate.with_glossary() {
                set("glossary_id", glossary.into());
            }
            if let Some(context) = translate.in_context() {
                set("context", context.into());
            }
            if marked {
                set("tag_handling", "xml".into());
                set("ignore_tags", json!([DEEPL_KEPT]));
            }
        }
        Service::Google => {
            set("contents", Value::Array(items));
            set("targetLanguageCode", to.into());
            if let Some(from) = from {
                set("sourceLanguageCode", from.into());
            }
            set(
                "mimeType",
                if marked { "text/html" } else { "text/plain" }.into(),
            );
            if let (Some(glossary), Some((project, location))) =
                (translate.with_glossary(), api.project())
            {
                let name = format!("projects/{project}/locations/{location}/glossaries/{glossary}");
                set("glossaryConfig", json!({ "glossary": name }));
            }
        }
        Service::GoogleBasic | Service::LibreTranslate => {
            set("q", Value::Array(items));
            set("target", to.into());
            match from {
                Some(from) => set("source", from.into()),
                None if service == Service::LibreTranslate => set("source", "auto".into()),
                None => {}
            }
            set("format", if marked { "html" } else { "text" }.into());
        }
        Service::Azure => return Value::Array(items),
    }
    Value::Object(fields)
}

/// `body`, as [`body`] makes it for `api`, as the JSON that is sent: as it
/// is, and for a LibreTranslate server with a key with that key as the
/// member `api_key`, a secret of the text. So a key bound to hosts holds the
/// request to them, and no copy of it is left behind unwiped.
pub(crate) fn written(api: &Api, body: &Value) -> SecretText {
    let mut written = body.to_string();
    let (Service::LibreTranslate, Some(Carried::Key(key))) = (api.service(), api.carried()) else {
        return SecretText::plain(written);
    };
    let key = key.secret();
    // Room for every character escaped, which a printable one is by one
    // more, so no shorter copy is left behind by a buffer that grew.
    let room = key.expose().len().saturating_mul(2).saturating_add(2);
    let mut quoted = String::with_capacity(room);
    lunarlight_json::quote_into(&mut quoted, key.expose());
    // The body is an object that names its texts and its languages, so the
    // key is a member after others, before the brace that closes them.
    written.pop();
    SecretText::plain(written)
        .and(",\"api_key\":")
        .and_secret(key.derived(quoted))
        .and("}")
}

/// `text` as the service lists a text to translate: Azure's as an object
/// with its `Text`, every other's as the string alone.
pub(crate) fn item(service: Service, text: String) -> Value {
    match service {
        Service::Azure => json!({ "Text": text }),
        _ => Value::String(text),
    }
}

/// The request of `body`, as [`body`] writes it for `api`.
pub(crate) fn request(api: &Api, translate: &Translate, body: &Value, marked: bool) -> Request {
    let service = api.service();
    let base = api.base();
    let url = match (service, api.project()) {
        (Service::DeepL, _) => format!("{base}/v2/translate"),
        (Service::Google, Some((project, location))) => {
            format!("{base}/projects/{project}/locations/{location}:translateText")
        }
        (Service::Azure, _) => {
            let mut url = format!(
                "{base}/translate?api-version={AZURE_VERSION}&to={}",
                code(service, translate.target(), Way::To)
            );
            if let Some(from) = translate.source() {
                url.push_str("&from=");
                url.push_str(&code(service, from, Way::From));
            }
            if marked {
                url.push_str("&textType=html");
            }
            url
        }
        (Service::LibreTranslate, _) => format!("{base}/translate"),
        _ => base.to_owned(),
    };
    let mut request = Request::new(Method::Post, SecretText::plain(url))
        .json(body.to_string())
        .at_most(api.read_within().most_answer());
    if let Some(region) = api.at_region() {
        request = request.header("Ocp-Apim-Subscription-Region", SecretText::plain(region));
    }
    match (service, api.carried()) {
        (_, None) => request,
        (_, Some(Carried::Token(token))) => request.bearer(token),
        (Service::DeepL, Some(Carried::Key(key))) => {
            request.header("Authorization", key.under("DeepL-Auth-Key"))
        }
        (Service::Azure, Some(Carried::Key(key))) => {
            request.header("Ocp-Apim-Subscription-Key", key.value())
        }
        (Service::LibreTranslate, Some(Carried::Key(_))) => {
            request.sealed_from(&written(api, body))
        }
        (_, Some(Carried::Key(key))) => request.header("x-goog-api-key", key.value()),
    }
}

/// One translation as a service wrote it: the text, the language it says
/// it detected, and the characters it billed for it.
#[derive(Debug, Default)]
pub(crate) struct Said {
    pub(crate) text: String,
    pub(crate) detected: Option<String>,
    pub(crate) billed: Option<u64>,
}

#[derive(Deserialize)]
struct DeepL {
    translations: Vec<DeepLTranslation>,
}

#[derive(Deserialize)]
struct DeepLTranslation {
    text: String,
    detected_source_language: Option<String>,
    billed_characters: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Google {
    #[serde(default)]
    translations: Vec<GoogleTranslation>,
    glossary_translations: Option<Vec<GoogleTranslation>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleTranslation {
    translated_text: String,
    detected_language_code: Option<String>,
    detected_source_language: Option<String>,
}

#[derive(Deserialize)]
struct GoogleBasic {
    data: Google,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Azure {
    detected_language: Option<AzureDetected>,
    translations: Vec<AzureTranslation>,
}

#[derive(Deserialize)]
struct AzureDetected {
    language: String,
}

#[derive(Deserialize)]
struct AzureTranslation {
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Libre {
    translated_text: Vec<String>,
    detected_language: Option<Vec<LibreDetected>>,
}

#[derive(Deserialize)]
struct LibreDetected {
    language: String,
}

/// What `response` holds, which `api` answered to a request with a
/// glossary where `glossary` is true: each translation, in the order of
/// the texts, and the characters billed in all where the service counts
/// them apart from each.
///
/// # Errors
///
/// As [`answer`] reads a refusal or an answer that is no translation, and
/// [`Kind::Malformed`] where Google translated with a glossary and wrote
/// none of its translations.
pub(crate) fn said(
    api: &Api,
    response: &Response,
    glossary: bool,
) -> Result<(Vec<Said>, Option<u64>), Error> {
    let limits = api.read_within();
    let service = api.service();
    let google = |read: Google| {
        let translations = if glossary {
            read.glossary_translations
                .ok_or_else(|| Error::new(Kind::Malformed))?
        } else {
            read.translations
        };
        Ok::<_, Error>(
            translations
                .into_iter()
                .map(|translation| Said {
                    text: translation.translated_text,
                    detected: translation
                        .detected_language_code
                        .or(translation.detected_source_language),
                    billed: None,
                })
                .collect(),
        )
    };
    Ok(match service {
        Service::DeepL => {
            let read: DeepL = answer(response, service, &limits)?;
            let said = read
                .translations
                .into_iter()
                .map(|translation| Said {
                    text: translation.text,
                    detected: translation.detected_source_language,
                    billed: translation.billed_characters,
                })
                .collect();
            (said, None)
        }
        Service::Google => (google(answer(response, service, &limits)?)?, None),
        Service::GoogleBasic => {
            let read: GoogleBasic = answer(response, service, &limits)?;
            (google(read.data)?, None)
        }
        Service::Azure => {
            let read: Vec<Azure> = answer(response, service, &limits)?;
            let mut said = Vec::with_capacity(read.len());
            for text in read {
                let translation = text
                    .translations
                    .into_iter()
                    .next()
                    .ok_or_else(|| Error::new(Kind::Malformed))?;
                said.push(Said {
                    text: translation.text,
                    detected: text.detected_language.map(|detected| detected.language),
                    billed: None,
                });
            }
            let billed = response
                .headers
                .get("x-metered-usage")
                .and_then(|usage| usage.expose().trim().parse().ok());
            (said, billed)
        }
        Service::LibreTranslate => {
            let read: Libre = answer(response, service, &limits)?;
            let mut detected = read.detected_language.unwrap_or_default().into_iter();
            let said = read
                .translated_text
                .into_iter()
                .map(|text| Said {
                    text,
                    detected: detected.next().map(|detected| detected.language),
                    billed: None,
                })
                .collect();
            (said, None)
        }
    })
}

#[cfg(test)]
mod tests;
