//! A provider's API, as its client reaches it: which API it is, where it
//! answers, with what key, and how much of each answer is read.

use lunarlight_http::{Base, Credential, Plain};
use lunarlight_secret::Secret;

use crate::error::{Error, Kind};
use crate::schema::MOST_STEPS;

/// Anthropic's API. Anthropic's models on Microsoft Foundry and on Claude
/// Platform on AWS answer the same Messages API at a base of their own.
pub const ANTHROPIC_API: &str = "https://api.anthropic.com/v1";

/// The version of Anthropic's API the requests are written for, which each
/// names in `anthropic-version`. At this version a request takes no
/// temperature.
///
/// <https://platform.claude.com/docs/en/api/versioning>
pub const ANTHROPIC_VERSION: &str = "2026-10-21";

/// `OpenAI`'s API, whose Responses API is asked.
pub const OPENAI_API: &str = "https://api.openai.com/v1";

/// `TypeSafe`'s API, whose System One endpoint is asked.
///
/// <https://docs.typesafe.ai/api/system-one>
pub const TYPESAFE_API: &str = "https://api.typesafe.ai/v1";

/// Gemini's API, the Gemini Developer API's `v1beta`, the version that
/// takes a JSON Schema in `responseJsonSchema`.
pub const GEMINI_API: &str = "https://generativelanguage.googleapis.com/v1beta";

/// The endpoint prefix of the Bedrock runtime, whose URL in a region is
/// `https://bedrock-runtime.<region>.<partition's suffix>`, as
/// `lunarlight_aws::Endpoint::regional` writes it.
pub const BEDROCK_ENDPOINT: &str = "bedrock-runtime";

/// The service a Bedrock request is signed for, with AWS Signature
/// Version 4.
pub const BEDROCK_SERVICE: &str = "bedrock";

/// What a model is told of the schema where a chat-completions server is
/// not asked to hold the answer to it, before the schema itself.
pub const SCHEMA_TOLD: &str =
    "Answer with one JSON value, and nothing else, that meets this JSON Schema:";

/// The most bytes of an answer read, where the caller sets no other. The
/// longest answer a model writes, 128 thousand tokens of four bytes or so,
/// is half a megabyte, and the provider writes it as a JSON string, whose
/// escapes may double it.
pub const MOST_ANSWER_BYTES: usize = 2 << 20;

/// How deep the JSON of an answer may nest, the provider's and the model's
/// alike, where the caller sets no other: the provider's answer is half a
/// dozen deep, and a schema [`MOST_SCHEMA_DEPTH`](crate::MOST_SCHEMA_DEPTH).
pub const MOST_DEPTH: usize = 64;

/// The deepest a caller may set: one less than the 128 most JSON libraries
/// stop at, `serde_json` among them, which refuses the 128th container it
/// enters, so whatever reads an answer next reads it too.
pub const MOST_DEPTH_SET: usize = 127;

/// The most characters of what a provider or a model said that an error
/// quotes, where the caller sets no other: a sentence or two, never a page.
pub const MOST_EXCERPT: usize = 300;

/// A provider's API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Provider {
    /// Anthropic's Messages API, the answer held to the schema by
    /// `output_config.format`.
    ///
    /// <https://platform.claude.com/docs/en/build-with-claude/structured-outputs>
    Anthropic,
    /// `OpenAI`'s Responses API, the answer held to the schema by
    /// `text.format`, strictly.
    ///
    /// <https://developers.openai.com/api/docs/guides/structured-outputs>
    OpenAi,
    /// The chat completions a compatible server speaks, such as vLLM,
    /// Ollama, LM Studio, `llama.cpp`, `OpenRouter` or Mistral, the answer held
    /// to the schema by `response_format`, or told it where the server
    /// cannot hold it, as [`ChatFormat`] says.
    Chat,
    /// Gemini's `generateContent`, the answer held to the schema by
    /// `responseJsonSchema`.
    ///
    /// <https://ai.google.dev/gemini-api/docs/structured-output>
    Gemini,
    /// Amazon Bedrock's Converse API, the answer held to the schema by
    /// `outputConfig.textFormat`.
    ///
    /// <https://docs.aws.amazon.com/bedrock/latest/userguide/structured-output.html>
    Bedrock,
    /// `TypeSafe`'s System One API, which answers [`Questions`](crate::Questions)
    /// of a few fixed kinds, each with the probability of every option,
    /// rather than an answer within a schema.
    ///
    /// <https://docs.typesafe.ai/api/system-one>
    TypeSafe,
    /// The models Cloudflare Workers AI runs, asked through a Worker's
    /// binding, `env.AI.run(model, inputs)`, the answer held to the schema
    /// by `response_format`, as [`ChatFormat`] says. Its REST API is a
    /// chat-completions server at
    /// `https://api.cloudflare.com/client/v4/accounts/<account>/ai/v1`.
    ///
    /// <https://developers.cloudflare.com/workers-ai/features/json-mode/>
    WorkersAi,
    /// The models Spin runs, asked through its `llm` interface,
    /// `infer(model, prompt, params)`, which takes one prompt and holds the
    /// answer to no schema: the model is told the schema in the prompt.
    ///
    /// <https://spinframework.dev/v3/serverless-ai-api-guide>
    Spin,
}

impl Provider {
    /// Every provider.
    pub const ALL: [Self; 8] = [
        Self::Anthropic,
        Self::OpenAi,
        Self::Chat,
        Self::Gemini,
        Self::Bedrock,
        Self::TypeSafe,
        Self::WorkersAi,
        Self::Spin,
    ];

    /// Its name, in lower case: `anthropic`, `openai`, `chat`, `gemini`,
    /// `bedrock`, `typesafe`, `workers-ai` or `spin`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::OpenAi => "openai",
            Self::Chat => "chat",
            Self::Gemini => "gemini",
            Self::Bedrock => "bedrock",
            Self::TypeSafe => "typesafe",
            Self::WorkersAi => "workers-ai",
            Self::Spin => "spin",
        }
    }

    /// Whether its host runs the model beside the caller, reached through a
    /// binding rather than a URL: Workers AI and Spin. Such a model is
    /// asked by an [`Inference`](crate::Inference), which has no URL, no
    /// header and no status.
    #[must_use]
    pub const fn bound(self) -> bool {
        matches!(self, Self::WorkersAi | Self::Spin)
    }

    /// Whether it is asked to hold the answer to the schema as a
    /// [`ChatFormat`] says, which [`Api::chat_format`] sets: a
    /// chat-completions server and a model Workers AI runs, which take
    /// every format. Every other provider holds the answer its own way, or,
    /// as Spin does, is always told the schema, and reads no format set.
    #[must_use]
    pub const fn takes_chat_format(self) -> bool {
        matches!(self, Self::Chat | Self::WorkersAi)
    }
}

// `Provider::named`, the provider whose name a caller or a file wrote, and
// `Provider::nearest`, the one a misspelt name most likely meant.
lunarlight_named::named!(Provider);

/// How a chat-completions server, or a model Workers AI runs, is asked to
/// hold the answer to the schema.
///
/// Most compatible servers take a JSON Schema in `response_format`, as
/// `OpenAI`'s own chat completions do, under a name. Workers AI's JSON Mode
/// takes the schema alone in its place. Some servers take only JSON of any
/// shape, and some nothing at all. Where the server cannot hold the answer
/// to the schema, the model is told it, after the instructions, and the
/// answer is checked against it all the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ChatFormat {
    /// `response_format` of `json_schema`, the schema under its name,
    /// strictly, as `OpenAI`'s chat completions take it. The default of a
    /// chat server.
    #[default]
    JsonSchema,
    /// `response_format` of `json_schema`, the schema alone in
    /// `json_schema`: `{"type": "json_schema", "json_schema": <a JSON
    /// Schema>}`, the shape Workers AI's JSON Mode page writes, with no
    /// name and no `strict` around the schema. The default of Workers AI,
    /// since that page is the one shape it documents for its binding.
    ///
    /// <https://developers.cloudflare.com/workers-ai/features/json-mode/>
    SchemaAlone,
    /// `response_format` of `json_object`, and the schema told.
    JsonObject,
    /// No `response_format`, and the schema told.
    Told,
}

impl ChatFormat {
    /// Every format.
    pub const ALL: [Self; 4] = [
        Self::JsonSchema,
        Self::SchemaAlone,
        Self::JsonObject,
        Self::Told,
    ];

    /// Its name, in `snake_case`: `json_schema`, `schema_alone`,
    /// `json_object` or `told`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::JsonSchema => "json_schema",
            Self::SchemaAlone => "schema_alone",
            Self::JsonObject => "json_object",
            Self::Told => "told",
        }
    }

    /// Whether the server is asked to hold the answer to the schema, so
    /// the model is not told it.
    pub(crate) const fn holds(self) -> bool {
        matches!(self, Self::JsonSchema | Self::SchemaAlone)
    }
}

// `ChatFormat::named`, the format whose name a caller or a file wrote, and
// `ChatFormat::nearest`, the one a misspelt name most likely meant.
lunarlight_named::named!(ChatFormat);

/// How much of an answer is read, and how much of what was said an error
/// quotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    answer: usize,
    depth: usize,
    excerpt: usize,
    steps: usize,
}

/// [`MOST_ANSWER_BYTES`], [`MOST_DEPTH`], [`MOST_EXCERPT`] and
/// [`MOST_STEPS`](crate::MOST_STEPS).
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

impl Limits {
    /// The reader's own limits: [`MOST_ANSWER_BYTES`] of an answer, JSON
    /// nested [`MOST_DEPTH`] deep, [`MOST_EXCERPT`] characters quoted and
    /// [`MOST_STEPS`](crate::MOST_STEPS) to check an answer against its
    /// schema.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            answer: MOST_ANSWER_BYTES,
            depth: MOST_DEPTH,
            excerpt: MOST_EXCERPT,
            steps: MOST_STEPS,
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
    /// cuts it: withheld again after the cut, which may lengthen a cut
    /// that reads as a credential cut short.
    #[must_use]
    pub const fn excerpt(self, characters: usize) -> Self {
        Self {
            excerpt: characters,
            ..self
        }
    }

    /// The same limits, checking an answer against its schema in at most
    /// `steps`, and at least one: a step for each schema applied to a value
    /// of the answer, each member looked up by its name and each pair of
    /// values compared.
    #[must_use]
    pub fn steps(self, steps: usize) -> Self {
        Self {
            steps: steps.max(1),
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

    /// The most steps a check of an answer against its schema takes.
    #[must_use]
    pub const fn most_steps(self) -> usize {
        self.steps
    }
}

/// A provider's API at its base, with the key its requests carry and the
/// limits its answers are read within; or a model a host runs, reached
/// through its binding with neither.
///
/// Its `Debug` shows no key: the key is a [`Secret`], checked as `http`'s
/// [`Credential`] checks one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Api {
    provider: Provider,
    base: String,
    plain: Plain,
    key: Option<Credential>,
    key_header: Option<String>,
    limits: Limits,
    chat: ChatFormat,
    told: String,
}

impl Api {
    /// The API of `provider` at `base`, checked as `plain` allows.
    fn new(provider: Provider, base: &str, plain: Plain) -> Result<Self, Error> {
        let base = Base::new(base, plain).map_err(|_| Error::new(Kind::BadUrl))?;
        Ok(Self {
            provider,
            base: base.as_str().trim_end_matches('/').to_owned(),
            plain,
            key: None,
            key_header: None,
            limits: Limits::new(),
            chat: ChatFormat::default(),
            told: SCHEMA_TOLD.to_owned(),
        })
    }

    /// The API of `provider` at a base this crate names, which is `https`.
    fn public(provider: Provider, base: &'static str) -> Self {
        Self {
            provider,
            base: base.to_owned(),
            plain: Plain::Refused,
            key: None,
            key_header: None,
            limits: Limits::new(),
            chat: ChatFormat::default(),
            told: SCHEMA_TOLD.to_owned(),
        }
    }

    /// Anthropic's API, at [`ANTHROPIC_API`].
    #[must_use]
    pub fn anthropic() -> Self {
        Self::public(Provider::Anthropic, ANTHROPIC_API)
    }

    /// `OpenAI`'s API, at [`OPENAI_API`].
    #[must_use]
    pub fn openai() -> Self {
        Self::public(Provider::OpenAi, OPENAI_API)
    }

    /// Gemini's API, at [`GEMINI_API`].
    #[must_use]
    pub fn gemini() -> Self {
        Self::public(Provider::Gemini, GEMINI_API)
    }

    /// `TypeSafe`'s API, at [`TYPESAFE_API`], which is asked
    /// [`Questions`](crate::Questions) by [`decide`](Self::decide), its key
    /// as a bearer token.
    #[must_use]
    pub fn typesafe() -> Self {
        Self::public(Provider::TypeSafe, TYPESAFE_API)
    }

    /// The models Cloudflare Workers AI runs, reached through a Worker's
    /// binding and asked by [`infer`](Self::infer): it has no base and no
    /// key.
    ///
    /// It holds the answer to the schema as Workers AI's JSON Mode page
    /// writes it, [`ChatFormat::SchemaAlone`]: `response_format` of
    /// `{"type": "json_schema", "json_schema": <a JSON Schema>}`, the
    /// schema directly under `json_schema`. That page shows no other shape,
    /// and nothing it says has a model take `OpenAI`'s, the schema under a
    /// name; a caller whose model is known to take that one asks for it with
    /// [`chat_format`](Self::chat_format).
    ///
    /// JSON Mode does not stream, which an inference never asks for. Where
    /// the model cannot meet the schema, the binding throws `JSON Mode
    /// couldn't be met`, which [`Inference::failed`](crate::Inference::failed)
    /// tells as [`Kind::NotJson`], as it would tell an answer that is no
    /// JSON.
    ///
    /// <https://developers.cloudflare.com/workers-ai/features/json-mode/>
    #[must_use]
    pub fn workers_ai() -> Self {
        Self {
            chat: ChatFormat::SchemaAlone,
            ..Self::public(Provider::WorkersAi, "")
        }
    }

    /// The models Spin runs, reached through its `llm` interface and asked
    /// by [`infer`](Self::infer): it has no base and no key.
    #[must_use]
    pub fn spin() -> Self {
        Self::public(Provider::Spin, "")
    }

    /// A chat-completions server at `base`, below which it answers
    /// `/chat/completions`: `https`, or plain `http` to this machine, where
    /// Ollama, LM Studio, vLLM and `llama.cpp` listen. There is no default
    /// base: a server is the caller's to name.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is no such URL.
    pub fn chat(base: &str) -> Result<Self, Error> {
        Self::new(Provider::Chat, base, Plain::Loopback)
    }

    /// A chat-completions server at `base`, which may be plain `http` to any
    /// host, for a server on a network the caller trusts that serves no
    /// TLS. Whoever is on the way reads its key and every prompt, so the
    /// caller asks for it by name; [`chat`](Self::chat) takes plain `http`
    /// to this machine alone.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is no URL of a host.
    pub fn chat_allowing_http(base: &str) -> Result<Self, Error> {
        Self::new(Provider::Chat, base, Plain::Allowed)
    }

    /// Bedrock's runtime at `base`, such as
    /// `https://bedrock-runtime.eu-west-1.amazonaws.com`, which
    /// `lunarlight_aws::Endpoint::regional(BEDROCK_ENDPOINT, region)` writes
    /// for a region in any partition.
    ///
    /// With a [`key`](Self::key), a Bedrock API key, a request carries it as
    /// a bearer token. Without one, a request carries no credential, and its
    /// caller signs it with AWS Signature Version 4 for the service
    /// [`BEDROCK_SERVICE`] before it is sent, as `lunarlight_aws::Signer`
    /// signs one: this crate reads no clock and holds no AWS keys.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is not an `https` URL.
    pub fn bedrock(base: &str) -> Result<Self, Error> {
        Self::new(Provider::Bedrock, base, Plain::Refused)
    }

    /// Bedrock's runtime at `base`, as [`bedrock`](Self::bedrock) says,
    /// which may be plain `http` to any host: a stand-in for Bedrock on a
    /// network the caller trusts, or a proxy there that serves no TLS.
    /// Whoever is on the way reads every prompt and answer, and a key or a
    /// signature with them, which may be sent again until it expires.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is no URL of a host.
    pub fn bedrock_allowing_http(base: &str) -> Result<Self, Error> {
        Self::new(Provider::Bedrock, base, Plain::Allowed)
    }

    /// The same provider at `base`, such as Anthropic's models on Microsoft
    /// Foundry, a proxy, or a gateway: `https`, or plain `http` where this
    /// API took it to this machine.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is no such URL, and
    /// [`Kind::Unsupported`] for a model a host runs, which has no URL.
    pub fn at(self, base: &str) -> Result<Self, Error> {
        self.reached()?;
        let moved = Self::new(self.provider, base, self.plain)?;
        Ok(Self {
            base: moved.base,
            ..self
        })
    }

    /// The same provider at `base`, which may be plain `http` to any host,
    /// for a server on a network the caller trusts that serves no TLS.
    /// Whoever is on the way reads its key and every prompt.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is no URL of a host, and
    /// [`Kind::Unsupported`] for a model a host runs, which has no URL.
    pub fn at_allowing_http(self, base: &str) -> Result<Self, Error> {
        self.reached()?;
        let moved = Self::new(self.provider, base, Plain::Allowed)?;
        Ok(Self {
            base: moved.base,
            plain: Plain::Allowed,
            ..self
        })
    }

    /// The same API, its requests carrying `key` each provider's own way:
    /// Anthropic's in `x-api-key`, Gemini's in `x-goog-api-key`, and the
    /// others' as a bearer token.
    ///
    /// # Errors
    ///
    /// [`Kind::BadKey`] where `key` is empty, or holds a byte that is not
    /// printable ASCII or a space, or a space at an end: its header would
    /// not carry it as it is, and a line end in it would end the header and
    /// write another. [`Kind::Unsupported`] for a model a host runs, which
    /// its binding reaches with no key.
    pub fn key(self, key: Secret<String>) -> Result<Self, Error> {
        self.reached()?;
        let key = Credential::new(key).map_err(|_| Error::new(Kind::BadKey))?;
        Ok(Self {
            key: Some(key),
            ..self
        })
    }

    /// The same API, its key sent alone in the header `name` in place of
    /// the provider's own way, as Azure's `OpenAI` takes it in `api-key`.
    #[must_use]
    pub fn key_header(self, name: &str) -> Self {
        Self {
            key_header: Some(name.to_owned()),
            ..self
        }
    }

    /// The same API, its answers read within `limits`.
    #[must_use]
    pub fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// The same API, a chat-completions server or a model Workers AI runs
    /// asked to hold the answer to the schema as `format` says, as
    /// [`Provider::takes_chat_format`] tells. Another provider holds it its
    /// own way, and reads no format set.
    #[must_use]
    pub fn chat_format(self, format: ChatFormat) -> Self {
        Self {
            chat: format,
            ..self
        }
    }

    /// The same API, telling a model the schema with `text` in place of
    /// [`SCHEMA_TOLD`], where a chat-completions server or Workers AI is
    /// not asked to hold the answer to it, and always to a model Spin runs.
    #[must_use]
    pub fn schema_told(self, text: &str) -> Self {
        Self {
            told: text.to_owned(),
            ..self
        }
    }

    /// Which provider's API it is.
    #[must_use]
    pub const fn provider(&self) -> Provider {
        self.provider
    }

    /// The base, as written, without a `/` at its end; empty for a model a
    /// host runs, which has none.
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// Whether it is reached at a URL, as every provider is but a model a
    /// host runs.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where its host runs it.
    fn reached(&self) -> Result<(), Error> {
        if self.provider.bound() {
            return Err(Error::new(Kind::Unsupported));
        }
        Ok(())
    }

    /// The limits its answers are read within.
    #[must_use]
    pub const fn read_within(&self) -> Limits {
        self.limits
    }

    /// Whether a request is left for its caller to sign: one to Bedrock
    /// with no key.
    #[must_use]
    pub const fn signed_by_caller(&self) -> bool {
        matches!(self.provider, Provider::Bedrock) && self.key.is_none()
    }

    pub(crate) const fn secret(&self) -> Option<&Credential> {
        self.key.as_ref()
    }

    pub(crate) fn header(&self) -> Option<&str> {
        self.key_header.as_deref()
    }

    pub(crate) const fn format(&self) -> ChatFormat {
        self.chat
    }

    pub(crate) fn told(&self) -> &str {
        &self.told
    }
}

#[cfg(test)]
mod tests;
