//! DeepL's glossaries: created, listed and deleted, each a request of its
//! own, as its multilingual glossaries of `v3` are.
//!
//! A glossary holds dictionaries, each the terms of one pair of languages,
//! sent as DeepL's TSV: a source term and its target term on each line,
//! with a tab between. So a term holds no control character, which a tab
//! and a line end are, and no space at an end, which DeepL refuses.
//!
//! <https://developers.deepl.com/api-reference/multilingual-glossaries>
//!
//! Google's glossaries are made from a file in Cloud Storage, which is the
//! caller's to write and to manage: a [`Translate`](crate::Translate)
//! names one by its id.

use std::collections::BTreeSet;
use std::marker::PhantomData;

use lunarlight_http::{Flow, Method, Request, Response, Step};
use lunarlight_locale::Tag;
use lunarlight_secret::SecretText;
use serde::Deserialize;
use serde_json::json;

use crate::api::{Api, Carried, Service};
use crate::error::{Error, Kind};
use crate::language::{Way, code, detected};
use crate::read::answer;
use crate::refusal::refused;
use crate::text::glossary_id;

/// The most bytes of a glossary's name and of a term.
///
/// <https://developers.deepl.com/api-reference/glossaries>
pub const MOST_TERM: usize = 1024;

/// The most bytes of a glossary's terms, of all its dictionaries together:
/// 10 MiB.
pub const MOST_GLOSSARY: usize = 10 * 1024 * 1024;

/// The terms of one pair of languages: each source term, and the target
/// term it is translated as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dictionary {
    from: Tag,
    to: Tag,
    terms: Vec<(String, String)>,
}

impl Dictionary {
    /// The terms translating `from` into `to`, none yet.
    #[must_use]
    pub const fn new(from: Tag, to: Tag) -> Self {
        Self {
            from,
            to,
            terms: Vec::new(),
        }
    }

    /// The same, with `source` translated as `target`.
    #[must_use]
    pub fn term(mut self, source: &str, target: &str) -> Self {
        self.terms.push((source.to_owned(), target.to_owned()));
        self
    }

    /// Its terms, in order.
    #[must_use]
    pub fn terms(&self) -> &[(String, String)] {
        &self.terms
    }
}

/// A glossary to create: its name and its dictionaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glossary {
    name: String,
    dictionaries: Vec<Dictionary>,
}

impl Glossary {
    /// A glossary named `name`, with no dictionary yet.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            dictionaries: Vec::new(),
        }
    }

    /// The same, with `dictionary`.
    #[must_use]
    pub fn dictionary(mut self, dictionary: Dictionary) -> Self {
        self.dictionaries.push(dictionary);
        self
    }

    /// The body creating it, as DeepL takes it, the languages as `service`
    /// names them.
    ///
    /// # Errors
    ///
    /// [`Kind::BadGlossary`] where it is not one DeepL takes.
    fn body(&self, service: Service) -> Result<serde_json::Value, Error> {
        let refused = || Error::new(Kind::BadGlossary);
        if !term(&self.name) || self.dictionaries.is_empty() {
            return Err(refused());
        }
        let mut pairs = BTreeSet::new();
        let mut size = 0_usize;
        let mut dictionaries = Vec::with_capacity(self.dictionaries.len());
        for dictionary in &self.dictionaries {
            let from = code(service, &dictionary.from, Way::From);
            let to = code(service, &dictionary.to, Way::From);
            let mut sources = BTreeSet::new();
            let mut entries = String::new();
            for (source, target) in &dictionary.terms {
                if !term(source) || !term(target) || !sources.insert(source.as_str()) {
                    return Err(refused());
                }
                entries.push_str(source);
                entries.push('\t');
                entries.push_str(target);
                entries.push('\n');
            }
            size = size.saturating_add(entries.len());
            if dictionary.terms.is_empty() || !pairs.insert((from.clone(), to.clone())) {
                return Err(refused());
            }
            dictionaries.push(json!({
                "source_lang": from,
                "target_lang": to,
                "entries": entries,
                "entries_format": "tsv",
            }));
        }
        if size > MOST_GLOSSARY {
            return Err(refused());
        }
        Ok(json!({ "name": self.name, "dictionaries": dictionaries }))
    }
}

/// Whether `term` is a name or a term DeepL takes: 1 to [`MOST_TERM`]
/// bytes, no control character, and no space at an end.
fn term(term: &str) -> bool {
    (1..=MOST_TERM).contains(&term.len())
        && !term.chars().any(char::is_control)
        && term.trim() == term
}

/// What DeepL holds of one dictionary of a glossary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictionaryInfo {
    from: Option<Tag>,
    to: Option<Tag>,
    entries: u64,
}

impl DictionaryInfo {
    /// The language its source terms are in, where DeepL wrote it as a tag.
    #[must_use]
    pub const fn from(&self) -> Option<&Tag> {
        self.from.as_ref()
    }

    /// The language its target terms are in, where DeepL wrote it as a tag.
    #[must_use]
    pub const fn to(&self) -> Option<&Tag> {
        self.to.as_ref()
    }

    /// How many terms it holds.
    #[must_use]
    pub const fn entries(&self) -> u64 {
        self.entries
    }
}

/// What DeepL holds of a glossary: its id, its name, its dictionaries, and
/// when it was created, as DeepL writes the time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlossaryInfo {
    id: String,
    name: String,
    dictionaries: Vec<DictionaryInfo>,
    created: String,
}

impl GlossaryInfo {
    /// Its id, which a [`Translate`](crate::Translate) names it by.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its dictionaries.
    #[must_use]
    pub fn dictionaries(&self) -> &[DictionaryInfo] {
        &self.dictionaries
    }

    /// When it was created, in ISO 8601 as DeepL writes it.
    #[must_use]
    pub fn created(&self) -> &str {
        &self.created
    }
}

#[derive(Deserialize)]
struct Held {
    glossary_id: String,
    name: String,
    #[serde(default)]
    dictionaries: Vec<HeldDictionary>,
    creation_time: String,
}

#[derive(Deserialize)]
struct HeldDictionary {
    source_lang: String,
    target_lang: String,
    entry_count: u64,
}

#[derive(Deserialize)]
struct Listed {
    glossaries: Vec<Held>,
}

impl From<Held> for GlossaryInfo {
    fn from(held: Held) -> Self {
        Self {
            id: held.glossary_id,
            name: held.name,
            dictionaries: held
                .dictionaries
                .into_iter()
                .map(|dictionary| DictionaryInfo {
                    from: detected(Some(&dictionary.source_lang)),
                    to: detected(Some(&dictionary.target_lang)),
                    entries: dictionary.entry_count,
                })
                .collect(),
            created: held.creation_time,
        }
    }
}

/// What a glossary's request is answered with, read from its answer.
pub trait Managed: Sized {
    /// What `response`, which `api` answered, holds.
    ///
    /// # Errors
    ///
    /// The refusal it is, or [`Kind::Malformed`] and the like where it is
    /// not the answer DeepL writes.
    fn managed(api: &Api, response: &Response) -> Result<Self, Error>;
}

/// A glossary created: what DeepL holds of it.
impl Managed for GlossaryInfo {
    fn managed(api: &Api, response: &Response) -> Result<Self, Error> {
        let held: Held = answer(response, api.service(), &api.read_within())?;
        Ok(held.into())
    }
}

/// The glossaries listed.
impl Managed for Vec<GlossaryInfo> {
    fn managed(api: &Api, response: &Response) -> Result<Self, Error> {
        let listed: Listed = answer(response, api.service(), &api.read_within())?;
        Ok(listed.glossaries.into_iter().map(Into::into).collect())
    }
}

/// A glossary deleted: nothing, its answer's body unread.
impl Managed for () {
    fn managed(api: &Api, response: &Response) -> Result<Self, Error> {
        if response.succeeded() {
            Ok(())
        } else {
            Err(refused(response, api.service(), &api.read_within()))
        }
    }
}

/// One request about DeepL's glossaries, held as values: the request to
/// send, and the reading of its answer as `T`.
///
/// It is a [`Flow`] of one request, so [`run`](lunarlight_http::run) sends it
/// through any client.
#[derive(Debug, Clone)]
pub struct Manage<T> {
    api: Api,
    request: Request,
    read: PhantomData<fn() -> T>,
}

impl<T: Managed> Manage<T> {
    fn new(api: &Api, method: Method, path: &str) -> Result<Self, Error> {
        let Some(Carried::Key(key)) = api.carried().filter(|_| api.service() == Service::DeepL)
        else {
            return Err(Error::new(Kind::Unsupported));
        };
        let request = Request::new(method, SecretText::plain(format!("{}{path}", api.base())))
            .header("Authorization", key.under("DeepL-Auth-Key"))
            .at_most(api.read_within().most_answer());
        Ok(Self {
            api: api.clone(),
            request,
            read: PhantomData,
        })
    }

    /// The request to send.
    #[must_use]
    pub const fn request(&self) -> &Request {
        &self.request
    }

    /// What `response` holds.
    ///
    /// # Errors
    ///
    /// Where DeepL refused the request, as a [`Call`](crate::Call)'s are
    /// read, [`Kind::NotFound`] for a glossary that is not there among
    /// them; and where its answer is not what DeepL writes.
    pub fn read(&self, response: &Response) -> Result<T, Error> {
        T::managed(&self.api, response)
    }
}

impl<T: Managed> Flow for Manage<T> {
    type Output = T;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// As [`Manage::read`] says.
    fn answer(&mut self, response: Response) -> Result<Step<T>, Error> {
        self.read(&response).map(Step::Done)
    }
}

/// The path of DeepL's glossaries.
const GLOSSARIES: &str = "/v3/glossaries";

impl Api {
    /// The request creating `glossary` at DeepL, answered with what DeepL
    /// holds of it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadGlossary`] where it is not one DeepL takes, and
    /// [`Kind::Unsupported`] for any service but DeepL, or with no key.
    pub fn create_glossary(&self, glossary: &Glossary) -> Result<Manage<GlossaryInfo>, Error> {
        let manage = Manage::new(self, Method::Post, GLOSSARIES)?;
        let body = glossary.body(self.service())?;
        Ok(Manage {
            request: manage.request.json(body.to_string()),
            ..manage
        })
    }

    /// The request listing the glossaries DeepL holds.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any service but DeepL, or with no key.
    pub fn list_glossaries(&self) -> Result<Manage<Vec<GlossaryInfo>>, Error> {
        Manage::new(self, Method::Get, GLOSSARIES)
    }

    /// The request deleting the glossary of `id` at DeepL.
    ///
    /// # Errors
    ///
    /// [`Kind::BadGlossary`] where `id` is not 1 to
    /// [`MOST_NAME`](crate::MOST_NAME) ASCII letters, digits, `-` and `_`,
    /// and [`Kind::Unsupported`] for any service but DeepL, or with no key.
    pub fn delete_glossary(&self, id: &str) -> Result<Manage<()>, Error> {
        if !glossary_id(id) {
            return Err(Error::new(Kind::BadGlossary));
        }
        Manage::new(self, Method::Delete, &format!("{GLOSSARIES}/{id}"))
    }
}

#[cfg(test)]
mod tests;
