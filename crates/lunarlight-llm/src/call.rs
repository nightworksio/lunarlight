//! One question to one model: the request written, and its answer read.

use lunarlight_http::{Flow, Request, Response, Step, TooLong};

use crate::answer::{Answer, json};
use crate::api::{Api, ChatFormat, Limits, Provider};
use crate::ask::Ask;
use crate::error::{InferError, Kind};
use crate::schema::Schema;
use crate::{anthropic, bedrock, chat, gemini, openai, refusal};

impl Api {
    /// The call asking `ask` of this API: its request, and the reading of
    /// its answer.
    ///
    /// ```
    /// use lunarlight_llm::{Api, Ask, Message, Schema};
    /// use lunarlight_secret::Secret;
    /// use serde_json::json;
    ///
    /// let schema = Schema::new(json!({
    ///     "type": "object",
    ///     "properties": { "title": { "type": "string" } },
    ///     "required": ["title"],
    ///     "additionalProperties": false
    /// }))?;
    /// let ask = Ask::new("gemini-3-flash", schema, 256).message(Message::user("A long text."));
    /// let call = Api::gemini().key(Secret::new("test-key".to_owned()))?.call(&ask)?;
    /// assert_eq!(
    ///     call.request().url.expose().as_str(),
    ///     "https://generativelanguage.googleapis.com/v1beta/models/gemini-3-flash:generateContent"
    /// );
    /// // `lunarlight_http::run(call, &client).await` sends it and reads the answer.
    /// # Ok::<(), lunarlight_llm::InferError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::BadModel`], [`Kind::BadMessages`] and [`Kind::BadSetting`]
    /// where the ask is not one every provider takes, and
    /// [`Kind::Unsupported`] where this provider takes no part of it, or is
    /// not asked by a request of an ask: `TypeSafe`, which is asked
    /// [`Questions`](crate::Questions) by [`decide`](Self::decide), and a
    /// model a host runs, which is asked by [`infer`](Self::infer).
    pub fn call(&self, ask: &Ask) -> Result<Call, InferError> {
        ask.checked()?;
        let (reader, request) = match self.provider() {
            Provider::Anthropic => (Reader::Anthropic, anthropic::request(self, ask)?),
            Provider::OpenAi => (Reader::OpenAi, openai::request(self, ask)),
            Provider::Chat => (Reader::Chat(self.format()), chat::request(self, ask)),
            Provider::Gemini => (Reader::Gemini, gemini::request(self, ask)?),
            Provider::Bedrock => (Reader::Bedrock, bedrock::request(self, ask)),
            Provider::TypeSafe | Provider::WorkersAi | Provider::Spin => {
                return Err(InferError::new(Kind::Unsupported));
            }
        };
        Ok(Call {
            provider: self.provider(),
            reader,
            limits: self.read_within(),
            schema: ask.schema().clone(),
            request,
        })
    }
}

/// How a call's answer is read: by the API it asked, and a chat server's
/// by how it was asked to hold the answer to the schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reader {
    Anthropic,
    OpenAi,
    Chat(ChatFormat),
    Gemini,
    Bedrock,
}

/// One question to one model, held as values: the request to send, and the
/// reading of the answer to it.
///
/// It is a [`Flow`] of one request, so [`run`](lunarlight_http::run) sends it
/// through any client. A request to Bedrock with no key is signed by its
/// caller before it is sent: take it with [`request`](Self::request), sign
/// it, send it, and hand the answer to [`read`](Self::read).
#[derive(Debug, Clone)]
pub struct Call {
    provider: Provider,
    reader: Reader,
    limits: Limits,
    schema: Schema,
    request: Request,
}

impl Call {
    /// The request to send.
    #[must_use]
    pub const fn request(&self) -> &Request {
        &self.request
    }

    /// The provider it asks.
    #[must_use]
    pub const fn provider(&self) -> Provider {
        self.provider
    }

    /// The answer `response` holds.
    ///
    /// # Errors
    ///
    /// Where the provider refused the request, as [`Kind::Unauthorized`],
    /// [`Kind::RateLimited`], [`Kind::Quota`], [`Kind::Overloaded`],
    /// [`Kind::ContextTooLong`], [`Kind::Rejected`] or
    /// [`Kind::ServerError`]; where its answer is longer or deeper than is
    /// read, or not its API's JSON; and where the model declined, was cut
    /// off, or wrote what is not JSON or does not meet the schema.
    pub fn read(&self, response: &Response) -> Result<Answer, InferError> {
        let envelope = envelope(response, &self.limits)?;
        let limits = &self.limits;
        let said = match self.reader {
            Reader::Anthropic => anthropic::said(envelope, limits),
            Reader::OpenAi => openai::said(envelope, limits),
            Reader::Chat(format) => chat::said(envelope, format, limits),
            Reader::Gemini => gemini::said(envelope, limits),
            Reader::Bedrock => bedrock::said(envelope, limits),
        }?;
        said.answer(&self.schema, limits)
    }
}

/// The JSON a provider answered with, read within `limits`.
///
/// # Errors
///
/// The refusal it is where it did not succeed, as [`refusal::refused`]
/// tells it; [`Kind::TooLong`] where it is longer than was read, naming
/// the limit that held;
/// [`Kind::Malformed`] where it is not JSON, or holds a key twice;
/// [`Kind::TooDeep`] where it nests deeper than is read.
pub(crate) fn envelope(
    response: &Response,
    limits: &Limits,
) -> Result<serde_json::Value, InferError> {
    if !response.succeeded() {
        return Err(refusal::refused(response, limits));
    }
    let body = response
        .body
        .as_deref()
        .ok_or_else(|| InferError::from(TooLong::new(response.most)))?;
    let text = std::str::from_utf8(body).map_err(|_| InferError::new(Kind::Malformed))?;
    json(text, limits).map_err(|kind| InferError::read(kind, limits))
}

impl Flow for Call {
    type Output = Answer;
    type Error = InferError;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// As [`Call::read`] says.
    fn answer(&mut self, response: Response) -> Result<Step<Answer>, InferError> {
        self.read(&response).map(Step::Done)
    }
}

#[cfg(test)]
mod tests;
