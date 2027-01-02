//! One request to translate: the request written, held to the service's
//! bounds, and its answer read; and texts too many for one request split
//! into as few as hold them.

use lunarlight_http::{Flow, Request, Response, Step};
use lunarlight_locale::Tag;

use crate::api::{Api, Bounds, Service};
use crate::error::{Error, Kind};
use crate::language::detected;
use crate::markup::{self, MarkupError};
use crate::text::{Text, Translate};
use crate::wire;

/// The texts of `translate` as `api` is sent them, and whether they are
/// markup: where any of them keeps a part, all of them are.
fn written(api: &Api, translate: &Translate) -> (Vec<String>, bool) {
    let marked = translate.all_texts().iter().any(Text::keeps);
    let texts = translate
        .all_texts()
        .iter()
        .map(|text| markup::write(text, api.service(), marked))
        .collect();
    (texts, marked)
}

/// What a text adds to a request: its code points, and the bytes of its
/// item in the body, the `,` before it but the first's included.
fn weight(service: Service, text: &str) -> (usize, usize) {
    let bytes = wire::item(service, text.to_owned()).to_string().len();
    (text.chars().count(), bytes.saturating_add(1))
}

/// How much a request may carry, and what it holds so far.
#[derive(Clone, Copy)]
struct Load {
    bounds: Bounds,
    texts: usize,
    characters: usize,
    bytes: usize,
}

impl Load {
    /// A request of no text yet, whose body without one is `empty` bytes
    /// long; less one byte, as the first text has no `,` before it.
    const fn new(bounds: Bounds, empty: usize) -> Self {
        Self {
            bounds,
            texts: 0,
            characters: 0,
            bytes: empty.saturating_sub(1),
        }
    }

    /// The load with one more text of `characters` and `bytes`, or the
    /// reason it would hold more than its bounds allow.
    fn with(&self, characters: usize, bytes: usize) -> Result<Self, Kind> {
        let over = |most: Option<usize>, held: usize| most.is_some_and(|most| held > most);
        let next = Self {
            bounds: self.bounds,
            texts: self.texts.saturating_add(1),
            characters: self.characters.saturating_add(characters),
            bytes: self.bytes.saturating_add(bytes),
        };
        if over(self.bounds.most_texts(), next.texts) {
            Err(Kind::TooMany)
        } else if over(self.bounds.most_text_characters(), characters)
            || over(self.bounds.most_characters(), next.characters)
            || over(self.bounds.most_bytes(), next.bytes)
        {
            Err(Kind::TooLarge)
        } else {
            Ok(next)
        }
    }
}

impl Api {
    /// What `translate` refuses before anything is written: no text, or
    /// what this service takes nothing of.
    fn checked(&self, translate: &Translate) -> Result<(), Error> {
        let service = self.service();
        if translate.all_texts().is_empty() {
            return Err(Error::new(Kind::NoTexts));
        }
        let formality = translate.at_formality().required() && !service.takes_formality();
        let glossary = translate.with_glossary().is_some()
            && (!service.takes_glossary()
                || self
                    .project()
                    .is_some_and(|(_, location)| location == "global"));
        if formality || glossary {
            return Err(Error::new(Kind::Unsupported));
        }
        Ok(())
    }

    /// The request of `texts`, as `written` writes them for `translate`.
    fn written_request(&self, translate: &Translate, texts: Vec<String>, marked: bool) -> Request {
        let items = texts
            .into_iter()
            .map(|text| wire::item(self.service(), text))
            .collect();
        let body = wire::body(self, translate, items, marked);
        wire::request(self, translate, &body, marked)
    }

    /// The bytes of the body of a request of `translate` with no text,
    /// its texts sent as markup where `marked` is true, the credential a
    /// service reads there among them.
    fn empty(&self, translate: &Translate, marked: bool) -> usize {
        let body = wire::body(self, translate, Vec::new(), marked);
        wire::written(self, &body).expose().len()
    }

    /// The call asking this service to translate `translate`: its request,
    /// and the reading of its answer.
    ///
    /// ```
    /// use lunarlight_locale::Tag;
    /// use lunarlight_secret::Secret;
    /// use lunarlight_translate::{Api, Text, Translate};
    ///
    /// let translate = Translate::new("de".parse::<Tag>()?)?
    ///     .text(Text::new().translate("Hello, ").keep("{name}").translate("!"));
    /// let call = Api::deepl()
    ///     .key(Secret::new("test-key:fx".to_owned()))?
    ///     .call(&translate)?;
    /// assert_eq!(
    ///     call.request().url.expose().as_str(),
    ///     "https://api-free.deepl.com/v2/translate"
    /// );
    /// // `lunarlight_http::run(call, &client).await?` sends it and reads the answer.
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::NoTexts`] where there is no text; [`Kind::Unsupported`]
    /// where the service cannot hold to the formality or reads no glossary;
    /// [`Kind::TooMany`] and [`Kind::TooLarge`] where the texts are more
    /// than its [`Bounds`] allow in one request, which
    /// [`batches`](Self::batches) splits them by, [`Error::text`] naming
    /// the first text that is too long.
    pub fn call(&self, translate: &Translate) -> Result<Call, Error> {
        self.checked(translate)?;
        let (texts, marked) = written(self, translate);
        let mut load = Load::new(self.sent_within(), self.empty(translate, marked));
        for (index, text) in texts.iter().enumerate() {
            let (characters, bytes) = weight(self.service(), text);
            load = load
                .with(characters, bytes)
                .map_err(|kind| Error::new(kind).about(index))?;
        }
        Ok(Call {
            api: self.clone(),
            texts: translate.all_texts().to_vec(),
            marked,
            glossary: translate.with_glossary().is_some(),
            request: self.written_request(translate, texts, marked),
        })
    }

    /// `translate` split into as few requests as hold its texts within this
    /// service's [`Bounds`], in order, each with its settings: the requests
    /// to [`call`](Self::call) in turn, whose translations together are
    /// those of every text.
    ///
    /// # Errors
    ///
    /// [`Kind::NoTexts`] and [`Kind::Unsupported`] as [`call`](Self::call)
    /// refuses them, and [`Kind::TooLarge`] where a text alone is longer
    /// than one request carries, [`Error::text`] naming it.
    pub fn batches(&self, translate: &Translate) -> Result<Vec<Translate>, Error> {
        self.checked(translate)?;
        // A batch whose texts keep no part is sent as they are, which is
        // no longer than as markup, with a body around them that may be a
        // byte longer: each is weighed as the longer of the two.
        let (texts, _) = written(self, translate);
        let empty = self
            .empty(translate, true)
            .max(self.empty(translate, false));
        let fresh = Load::new(self.sent_within(), empty);
        let mut batches = Vec::new();
        let mut batch = Vec::new();
        let mut load = fresh;
        for (index, (text, written)) in translate.all_texts().iter().zip(&texts).enumerate() {
            let (characters, bytes) = weight(self.service(), written);
            load = if let Ok(next) = load.with(characters, bytes) {
                next
            } else {
                let next = fresh
                    .with(characters, bytes)
                    .map_err(|kind| Error::new(kind).about(index))?;
                batches.push(translate.with_texts(std::mem::take(&mut batch)));
                next
            };
            batch.push(text.clone());
        }
        batches.push(translate.with_texts(batch));
        Ok(batches)
    }
}

/// One text's translation: the translated text, with each kept part as it
/// was written, or why it could not be read back with them; and the
/// language the service says the text was in, where it detected one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    text: Result<String, MarkupError>,
    detected: Option<Tag>,
}

impl Translation {
    /// The translated text, or why it could not be read back with its kept
    /// parts.
    ///
    /// # Errors
    ///
    /// The [`MarkupError`] reason.
    pub fn text(&self) -> Result<&str, MarkupError> {
        self.text.as_deref().map_err(|lost| *lost)
    }

    /// The translated text, taken.
    ///
    /// # Errors
    ///
    /// The [`MarkupError`] reason.
    pub fn into_text(self) -> Result<String, MarkupError> {
        self.text
    }

    /// The language the service says the text was in, where it detected
    /// one and wrote it as a tag.
    #[must_use]
    pub const fn detected(&self) -> Option<&Tag> {
        self.detected.as_ref()
    }
}

/// What a service answered: a translation of each text, in their order,
/// and the characters it billed, where it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translated {
    translations: Vec<Translation>,
    billed: Option<u64>,
}

impl Translated {
    /// The translations, one for each text, in their order.
    #[must_use]
    pub fn translations(&self) -> &[Translation] {
        &self.translations
    }

    /// The translations, taken.
    #[must_use]
    pub fn into_translations(self) -> Vec<Translation> {
        self.translations
    }

    /// The characters the service billed for the request: DeepL's
    /// `billed_characters` of each text together and Azure's
    /// `X-metered-usage`; nothing for a service that does not say.
    #[must_use]
    pub const fn billed(&self) -> Option<u64> {
        self.billed
    }
}

/// One request to translate, held as values: the request to send, and the
/// reading of the answer to it.
///
/// It is a [`Flow`] of one request, so [`run`](lunarlight_http::run) sends it
/// through any client.
#[derive(Debug, Clone)]
pub struct Call {
    api: Api,
    texts: Vec<Text>,
    marked: bool,
    glossary: bool,
    request: Request,
}

impl Call {
    /// The request to send.
    #[must_use]
    pub const fn request(&self) -> &Request {
        &self.request
    }

    /// The service it asks.
    #[must_use]
    pub const fn service(&self) -> Service {
        self.api.service()
    }

    /// The translations `response` holds.
    ///
    /// # Errors
    ///
    /// Where the service refused the request, as [`Kind::Unauthorized`],
    /// [`Kind::RateLimited`], [`Kind::Quota`], [`Kind::Overloaded`],
    /// [`Kind::UnsupportedLanguage`], [`Kind::TooMany`],
    /// [`Kind::TooLarge`], [`Kind::NotFound`], [`Kind::Rejected`] or
    /// [`Kind::ServerError`]; and where its answer is longer or deeper than
    /// is read, not its API's JSON, or holds another number of
    /// translations than there are texts. A text whose kept parts could
    /// not be read back is [`MarkupError`] in its own [`Translation`].
    pub fn read(&self, response: &Response) -> Result<Translated, Error> {
        let (said, billed) = wire::said(&self.api, response, self.glossary)?;
        if said.len() != self.texts.len() {
            return Err(Error::new(Kind::Malformed));
        }
        let each: Vec<u64> = said.iter().filter_map(|said| said.billed).collect();
        let billed = billed.or_else(|| {
            (!each.is_empty()).then(|| {
                each.iter()
                    .fold(0_u64, |sum, count| sum.saturating_add(*count))
            })
        });
        let translations = said
            .into_iter()
            .zip(&self.texts)
            .map(|(said, text)| Translation {
                text: markup::read(&said.text, text, self.api.service(), self.marked),
                detected: detected(said.detected.as_deref()),
            })
            .collect();
        Ok(Translated {
            translations,
            billed,
        })
    }
}

impl Flow for Call {
    type Output = Translated;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// As [`Call::read`] says.
    fn answer(&mut self, response: Response) -> Result<Step<Translated>, Error> {
        self.read(&response).map(Step::Done)
    }
}

#[cfg(test)]
mod tests;
