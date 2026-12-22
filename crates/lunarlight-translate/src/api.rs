//! A service's API, as its client reaches it: which service it is, where it
//! answers, with what key, how much one request may carry, and how much of
//! each answer is read.

use lunarlight_http::{Base, Credential, Plain};
use lunarlight_locale::Tag;
use lunarlight_secret::Secret;

use crate::error::{Error, Kind};
use crate::language::{Way, code};

/// DeepL's API on a paid plan.
pub const DEEPL_API: &str = "https://api.deepl.com";

/// DeepL's API on its free plan, whose keys end in [`DEEPL_FREE_SUFFIX`].
pub const DEEPL_FREE_API: &str = "https://api-free.deepl.com";

/// The end of a key of DeepL's free plan, which its own clients send to
/// [`DEEPL_FREE_API`] and every other key to [`DEEPL_API`].
pub const DEEPL_FREE_SUFFIX: &str = ":fx";

/// Google's Cloud Translation API, Advanced, its `v3`.
///
/// <https://docs.cloud.google.com/translate/docs/reference/rest/v3/projects.locations/translateText>
pub const GOOGLE_API: &str = "https://translation.googleapis.com/v3";

/// Google's Cloud Translation API, Basic, its `v2`.
///
/// <https://docs.cloud.google.com/translate/docs/reference/rest/v2/translate>
pub const GOOGLE_BASIC_API: &str = "https://translation.googleapis.com/language/translate/v2";

/// Azure's Translator, the global endpoint of its text translation.
///
/// <https://learn.microsoft.com/en-us/azure/ai-services/translator/text-translation/reference/v3/translate>
pub const AZURE_API: &str = "https://api.cognitive.microsofttranslator.com";

/// The version of Azure's Translator the requests are written for, which
/// each names in `api-version`.
pub const AZURE_VERSION: &str = "3.0";

/// The longest project, location, region or glossary id taken, in bytes:
/// Google's project ids are 30 at most and its glossary ids 63, so a name
/// this long is not one.
pub const MOST_NAME: usize = 128;

/// The most bytes of DeepL's request: 128 KiB, its body whole.
///
/// <https://developers.deepl.com/docs/resources/usage-limits>
pub const DEEPL_MOST_BYTES: usize = 128 * 1024;

/// The most texts Google's Advanced API takes in one request.
pub const GOOGLE_MOST_TEXTS: usize = 1024;

/// The most code points Google's Advanced API takes in one request, its
/// texts' together.
///
/// <https://docs.cloud.google.com/translate/quotas>
pub const GOOGLE_MOST_CHARACTERS: usize = 30_000;

/// The most texts Google's Basic API takes in one request.
pub const GOOGLE_BASIC_MOST_TEXTS: usize = 128;

/// The most bytes of Google's Basic request, its body whole.
pub const GOOGLE_BASIC_MOST_BYTES: usize = 100_000;

/// The most texts Azure's Translator takes in one request.
///
/// <https://learn.microsoft.com/en-us/azure/ai-services/translator/service-limits>
pub const AZURE_MOST_TEXTS: usize = 1000;

/// The most characters Azure's Translator takes in one request, its texts'
/// together.
pub const AZURE_MOST_CHARACTERS: usize = 50_000;

/// The most bytes of an answer read, where the caller sets no other: the
/// longest request a service takes, translated into a language that writes
/// it at four times the bytes, and its escapes, is less.
pub const MOST_ANSWER_BYTES: usize = 2 << 20;

/// How deep the JSON of an answer may nest, where the caller sets no
/// other: every service's answer is five deep at most, and its refusal
/// less.
pub const MOST_DEPTH: usize = 16;

/// The deepest a caller may set: one less than the 128 most JSON libraries
/// stop at, `serde_json` among them.
pub const MOST_DEPTH_SET: usize = 127;

/// The most characters of what a service said that an error quotes, where
/// the caller sets no other: a sentence or two, never a page.
pub const MOST_EXCERPT: usize = 300;

/// A machine translation service's API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Service {
    /// DeepL's API, its `v2/translate`, with its key in `Authorization`.
    ///
    /// <https://developers.deepl.com/api-reference/translate/request-translation>
    DeepL,
    /// Google's Cloud Translation, Advanced (`v3`), in a project's location,
    /// with an OAuth access token: the one of Google's that takes a
    /// glossary.
    Google,
    /// Google's Cloud Translation, Basic (`v2`), with an API key.
    GoogleBasic,
    /// Azure's Translator (`v3.0`), with its resource's key, and its region
    /// where the resource is not global, or a Microsoft Entra token.
    Azure,
    /// A LibreTranslate server, the caller's own or a hosted one, with the
    /// key it hands out where it asks for one.
    ///
    /// <https://docs.libretranslate.com/guides/api_usage/>
    LibreTranslate,
}

impl Service {
    /// Every service.
    pub const ALL: [Self; 5] = [
        Self::DeepL,
        Self::Google,
        Self::GoogleBasic,
        Self::Azure,
        Self::LibreTranslate,
    ];

    /// Its name, in lower case: `deepl`, `google`, `google-basic`, `azure`
    /// or `libretranslate`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::DeepL => "deepl",
            Self::Google => "google",
            Self::GoogleBasic => "google-basic",
            Self::Azure => "azure",
            Self::LibreTranslate => "libretranslate",
        }
    }

    /// How much one request to it may carry, as its documentation says.
    /// A LibreTranslate server sets its own, which its caller knows and
    /// sets with [`Api::bounds`].
    #[must_use]
    pub const fn bounds(self) -> Bounds {
        match self {
            Self::DeepL => Bounds::NONE.bytes(DEEPL_MOST_BYTES),
            Self::Google => Bounds::NONE
                .texts(GOOGLE_MOST_TEXTS)
                .characters(GOOGLE_MOST_CHARACTERS),
            Self::GoogleBasic => Bounds::NONE
                .texts(GOOGLE_BASIC_MOST_TEXTS)
                .bytes(GOOGLE_BASIC_MOST_BYTES),
            Self::Azure => Bounds::NONE
                .texts(AZURE_MOST_TEXTS)
                .characters(AZURE_MOST_CHARACTERS),
            Self::LibreTranslate => Bounds::NONE,
        }
    }

    /// Whether it reads a [`Translate`](crate::Translate)'s context:
    /// DeepL alone. Every other service translates without it.
    #[must_use]
    pub const fn takes_context(self) -> bool {
        matches!(self, Self::DeepL)
    }

    /// Whether it takes a glossary to translate with: DeepL, and Google's
    /// Advanced API in a location other than `global`.
    #[must_use]
    pub const fn takes_glossary(self) -> bool {
        matches!(self, Self::DeepL | Self::Google)
    }

    /// `to` as it names the language it translates to: `en-GB` as DeepL's
    /// `EN-GB`, `zh-TW` as Google's `zh-TW`, Azure's `zh-Hant` and
    /// DeepL's `ZH-HANT`.
    ///
    /// A tag that names no region where the service parts by one is read
    /// as CLDR reads it: a bare `en` is DeepL's `EN-US` and a bare `pt` its
    /// `PT-BR`. DeepL itself calls a bare `EN` or `PT` unspecified, so a
    /// caller that means Portugal's Portuguese names it, as `pt-PT`.
    #[must_use]
    pub fn target_code(self, to: &Tag) -> String {
        code(self, to, Way::To)
    }

    /// `from` as it names the language it translates from, which DeepL
    /// names by its language alone.
    #[must_use]
    pub fn source_code(self, from: &Tag) -> String {
        code(self, from, Way::From)
    }

    /// Whether it holds a translation to a formality: DeepL alone.
    #[must_use]
    pub const fn takes_formality(self) -> bool {
        matches!(self, Self::DeepL)
    }
}

// `Service::named`, the service whose name a caller or a file wrote, and
// `Service::nearest`, the one a misspelt name most likely meant.
lunarlight_named::named!(Service);

/// How much one request may carry: its texts, the code points of its texts
/// together and of each alone, as they are sent with their markup, and the
/// bytes of its body. Each is counted where it is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Bounds {
    texts: Option<usize>,
    characters: Option<usize>,
    text_characters: Option<usize>,
    bytes: Option<usize>,
}

impl Bounds {
    /// No bound at all.
    pub const NONE: Self = Self {
        texts: None,
        characters: None,
        text_characters: None,
        bytes: None,
    };

    /// The same bounds, with at most `most` texts in one request, and at
    /// least one.
    #[must_use]
    pub const fn texts(self, most: usize) -> Self {
        Self {
            texts: Some(if most == 0 { 1 } else { most }),
            ..self
        }
    }

    /// The same bounds, with at most `most` code points in the texts of one
    /// request together.
    #[must_use]
    pub const fn characters(self, most: usize) -> Self {
        Self {
            characters: Some(most),
            ..self
        }
    }

    /// The same bounds, with at most `most` code points in each text, as a
    /// LibreTranslate server's `--char-limit` counts them.
    #[must_use]
    pub const fn text_characters(self, most: usize) -> Self {
        Self {
            text_characters: Some(most),
            ..self
        }
    }

    /// The same bounds, with at most `most` bytes in the body of one
    /// request.
    #[must_use]
    pub const fn bytes(self, most: usize) -> Self {
        Self {
            bytes: Some(most),
            ..self
        }
    }

    /// The most texts in one request, where it is bounded.
    #[must_use]
    pub const fn most_texts(self) -> Option<usize> {
        self.texts
    }

    /// The most code points in one request's texts together, where it is
    /// bounded.
    #[must_use]
    pub const fn most_characters(self) -> Option<usize> {
        self.characters
    }

    /// The most code points in one text, where it is bounded.
    #[must_use]
    pub const fn most_text_characters(self) -> Option<usize> {
        self.text_characters
    }

    /// The most bytes in one request's body, where it is bounded.
    #[must_use]
    pub const fn most_bytes(self) -> Option<usize> {
        self.bytes
    }
}

/// How much of an answer is read, and how much of what was said an error
/// quotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    answer: usize,
    depth: usize,
    excerpt: usize,
}

/// [`MOST_ANSWER_BYTES`], [`MOST_DEPTH`] and [`MOST_EXCERPT`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

impl Limits {
    /// The reader's own limits: [`MOST_ANSWER_BYTES`] of an answer, JSON
    /// nested [`MOST_DEPTH`] deep and [`MOST_EXCERPT`] characters quoted.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            answer: MOST_ANSWER_BYTES,
            depth: MOST_DEPTH,
            excerpt: MOST_EXCERPT,
        }
    }

    /// The same limits, reading at most `bytes` of an answer, and at least
    /// one.
    #[must_use]
    pub fn answer(self, bytes: usize) -> Self {
        Self {
            answer: bytes.max(1),
            ..self
        }
    }

    /// The same limits, reading JSON nested at most `depth` deep: at least
    /// one, and at most [`MOST_DEPTH_SET`].
    #[must_use]
    pub fn depth(self, depth: usize) -> Self {
        Self {
            depth: depth.clamp(1, MOST_DEPTH_SET),
            ..self
        }
    }

    /// The same limits, quoting at most `characters` of what was said, as
    /// [`Quoted::excerpt`](lunarlight_secret::withheld::Quoted::excerpt)
    /// cuts it.
    #[must_use]
    pub const fn excerpt(self, characters: usize) -> Self {
        Self {
            excerpt: characters,
            ..self
        }
    }

    /// The most bytes of an answer read.
    #[must_use]
    pub const fn most_answer(self) -> usize {
        self.answer
    }

    /// How deep the JSON of an answer may nest.
    #[must_use]
    pub const fn most_depth(self) -> usize {
        self.depth
    }

    /// The most characters of what was said an error quotes.
    #[must_use]
    pub const fn most_excerpt(self) -> usize {
        self.excerpt
    }
}

/// How a request carries its credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Carried {
    /// The service's own key, in its own place.
    Key(Credential),
    /// An OAuth or Entra access token, as a bearer token.
    Token(Credential),
}

/// A service's API at its base, with the credential its requests carry,
/// how much one request may carry and the limits its answers are read
/// within.
///
/// Its `Debug` shows no key: the key is a [`Secret`], checked as `http`'s
/// [`Credential`] checks one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Api {
    service: Service,
    base: String,
    moved: bool,
    plain: Plain,
    carried: Option<Carried>,
    project: Option<(String, String)>,
    region: Option<String>,
    bounds: Bounds,
    limits: Limits,
}

impl Api {
    /// The API of `service` at a base this crate names, which is `https`.
    fn public(service: Service, base: &str) -> Self {
        Self {
            service,
            base: base.to_owned(),
            moved: false,
            plain: Plain::Refused,
            carried: None,
            project: None,
            region: None,
            bounds: service.bounds(),
            limits: Limits::new(),
        }
    }

    /// DeepL's API, at [`DEEPL_API`], or at [`DEEPL_FREE_API`] for a key of
    /// its free plan, as DeepL's own clients reach it.
    #[must_use]
    pub fn deepl() -> Self {
        Self::public(Service::DeepL, DEEPL_API)
    }

    /// Google's Advanced API, at [`GOOGLE_API`], in `project`, by its id or
    /// its number, and `location`, such as `global` or `us-central1`. Its
    /// requests carry an OAuth access token, set by [`token`](Self::token),
    /// which is the caller's to get and to renew.
    ///
    /// # Errors
    ///
    /// [`Kind::BadProject`] where `project` is not 1 to [`MOST_NAME`] ASCII
    /// lowercase letters, digits, `-`, `.` and `:`, as a project's id is
    /// written, or `location` is not 1 to [`MOST_NAME`] lowercase letters,
    /// digits and `-`.
    pub fn google(project: &str, location: &str) -> Result<Self, Error> {
        let project_mark = |byte: u8| matches!(byte, b'-' | b'.' | b':');
        if !named(project, project_mark) || !named(location, |byte| byte == b'-') {
            return Err(Error::new(Kind::BadProject));
        }
        Ok(Self {
            project: Some((project.to_owned(), location.to_owned())),
            ..Self::public(Service::Google, GOOGLE_API)
        })
    }

    /// Google's Basic API, at [`GOOGLE_BASIC_API`], its requests carrying
    /// an API key, set by [`key`](Self::key).
    #[must_use]
    pub fn google_basic() -> Self {
        Self::public(Service::GoogleBasic, GOOGLE_BASIC_API)
    }

    /// Azure's Translator, at [`AZURE_API`]. A resource in a region is
    /// reached with its [`region`](Self::region) beside its key, and one
    /// with a custom domain at that domain by [`at`](Self::at).
    #[must_use]
    pub fn azure() -> Self {
        Self::public(Service::Azure, AZURE_API)
    }

    /// A LibreTranslate server at `base`, below which it answers
    /// `/translate`: `https`, or plain `http` to this machine, where a
    /// server of the caller's own listens. There is no default base: a
    /// server is the caller's to name.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is no such URL.
    pub fn libretranslate(base: &str) -> Result<Self, Error> {
        Self::public(Service::LibreTranslate, "").moved_to(base, Plain::Loopback)
    }

    /// A LibreTranslate server at `base`, which may be plain `http` to any
    /// host, for a server on a network the caller trusts that serves no
    /// TLS. Whoever is on the way reads its key and every text, so the
    /// caller asks for it by name.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is no URL of a host.
    pub fn libretranslate_allowing_http(base: &str) -> Result<Self, Error> {
        Self::public(Service::LibreTranslate, "").moved_to(base, Plain::Allowed)
    }

    /// The same service at `base`, such as a proxy, a stand-in, or Azure's
    /// custom domain with its path, `https://<name>.cognitiveservices.azure.com/translator/text/v3.0`:
    /// `https`, or plain `http` where this API took it to this machine.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is no such URL.
    pub fn at(self, base: &str) -> Result<Self, Error> {
        let plain = self.plain;
        self.moved_to(base, plain)
    }

    /// The same service at `base`, which may be plain `http` to any host.
    /// Whoever is on the way reads its key and every text.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is no URL of a host.
    pub fn at_allowing_http(self, base: &str) -> Result<Self, Error> {
        self.moved_to(base, Plain::Allowed)
    }

    fn moved_to(self, base: &str, plain: Plain) -> Result<Self, Error> {
        let base = Base::new(base, plain).map_err(|_| Error::new(Kind::BadUrl))?;
        Ok(Self {
            base: base.as_str().trim_end_matches('/').to_owned(),
            moved: true,
            plain,
            ..self
        })
    }

    /// The same API, its requests carrying `key` each service's own way:
    /// DeepL's in `Authorization` as `DeepL-Auth-Key`, Google's Basic in
    /// `x-goog-api-key`, Azure's in `Ocp-Apim-Subscription-Key`, and a
    /// LibreTranslate server's as `api_key` in the body, which is then
    /// sealed.
    ///
    /// # Errors
    ///
    /// [`Kind::BadKey`] where `key` is empty, or holds a byte that is not
    /// printable ASCII or a space, or a space at an end. [`Kind::Unsupported`]
    /// for Google's Advanced API, which takes a [`token`](Self::token).
    pub fn key(self, key: Secret<String>) -> Result<Self, Error> {
        if self.service == Service::Google {
            return Err(Error::new(Kind::Unsupported));
        }
        let key = Credential::new(key).map_err(|_| Error::new(Kind::BadKey))?;
        Ok(Self {
            carried: Some(Carried::Key(key)),
            ..self
        })
    }

    /// The same API, its requests carrying `token`, an OAuth access token
    /// for Google's Advanced API or a Microsoft Entra token for Azure, as a
    /// bearer token.
    ///
    /// # Errors
    ///
    /// [`Kind::BadKey`] where `token` is not one a header carries as it is,
    /// and [`Kind::Unsupported`] for a service that takes a key alone.
    pub fn token(self, token: Secret<String>) -> Result<Self, Error> {
        if !matches!(self.service, Service::Google | Service::Azure) {
            return Err(Error::new(Kind::Unsupported));
        }
        let token = Credential::new(token).map_err(|_| Error::new(Kind::BadKey))?;
        Ok(Self {
            carried: Some(Carried::Token(token)),
            ..self
        })
    }

    /// The same API, its requests to Azure naming `region`, such as
    /// `westeurope`, in `Ocp-Apim-Subscription-Region`, as a resource that
    /// is not global asks.
    ///
    /// # Errors
    ///
    /// [`Kind::BadRegion`] where `region` is not 1 to [`MOST_NAME`] ASCII
    /// lowercase letters and digits, and [`Kind::Unsupported`] for any
    /// service but Azure.
    pub fn region(self, region: &str) -> Result<Self, Error> {
        if self.service != Service::Azure {
            return Err(Error::new(Kind::Unsupported));
        }
        if !named(region, |_| false) {
            return Err(Error::new(Kind::BadRegion));
        }
        Ok(Self {
            region: Some(region.to_owned()),
            ..self
        })
    }

    /// The same API, one request carrying at most what `bounds` allow in
    /// place of the service's own, [`Service::bounds`]: a LibreTranslate
    /// server's `--char-limit` and `--batch-limit`, or less than a service
    /// takes.
    #[must_use]
    pub fn bounds(self, bounds: Bounds) -> Self {
        Self { bounds, ..self }
    }

    /// The same API, its answers read within `limits`.
    #[must_use]
    pub fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// Which service's API it is.
    #[must_use]
    pub const fn service(&self) -> Service {
        self.service
    }

    /// The base its requests go to, as written, without a `/` at its end:
    /// DeepL's free plan's for a key of it, where no other base was set.
    #[must_use]
    pub fn base(&self) -> &str {
        let free = match &self.carried {
            Some(Carried::Key(key)) => key.secret().expose().ends_with(DEEPL_FREE_SUFFIX),
            _ => false,
        };
        if self.service == Service::DeepL && !self.moved && free {
            DEEPL_FREE_API
        } else {
            &self.base
        }
    }

    /// How much one request may carry.
    #[must_use]
    pub const fn sent_within(&self) -> Bounds {
        self.bounds
    }

    /// The limits its answers are read within.
    #[must_use]
    pub const fn read_within(&self) -> Limits {
        self.limits
    }

    pub(crate) const fn carried(&self) -> Option<&Carried> {
        self.carried.as_ref()
    }

    /// Google's project and location.
    pub(crate) fn project(&self) -> Option<(&str, &str)> {
        self.project
            .as_ref()
            .map(|(project, location)| (project.as_str(), location.as_str()))
    }

    pub(crate) fn at_region(&self) -> Option<&str> {
        self.region.as_deref()
    }
}

/// Whether `name` is 1 to [`MOST_NAME`] ASCII lowercase letters, digits and
/// the bytes `mark` takes: what goes into a URL's path or a header as it is.
pub(crate) fn named(name: &str, mark: impl Fn(u8) -> bool) -> bool {
    (1..=MOST_NAME).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || mark(byte))
}

#[cfg(test)]
mod tests;
