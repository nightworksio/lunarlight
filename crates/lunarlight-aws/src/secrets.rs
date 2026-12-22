//! AWS Secrets Manager: a secret asked for with `GetSecretValue`, and the
//! answer read into its value, or into the named values it holds.
//!
//! A platform that holds no file of its own for a secret, as a Lambda
//! function holds none, keeps its secrets in Secrets Manager and reads them
//! with its role before it starts its work. The request is a value to sign
//! with a [`Signer`](crate::Signer) and send through any client; the answer
//! is read here, every value in it a [`Secret`], and the body it came in
//! wiped once it is read.
//!
//! Secrets Manager's console keeps a secret as one JSON object of names and
//! their values, so [`SecretValue::values`] reads that object into a
//! [`Secret`] for each name, named by it, which a caller hands on to
//! wherever its other secrets are read.

use std::collections::BTreeMap;
use std::fmt;

use lunarlight_encoding::{decode_base64_into, decoded_base64_room};
use lunarlight_http::{Answered, Method, Request, Response, TooLong};
use lunarlight_json::{Document, New, Node, Options, Value, parse_object};
use lunarlight_secret::withheld::Quoted;
use lunarlight_secret::{Secret, SecretText};
use zeroize::{Zeroize, Zeroizing};

use crate::endpoint::Endpoint;
use crate::json::member;

/// The first label of Secrets Manager's host, and the name it signs with.
pub const SERVICE: &str = "secretsmanager";

/// Secrets Manager's identifier, by which [`configured`](crate::configured)
/// reads the variable naming its endpoint,
/// `AWS_ENDPOINT_URL_SECRETS_MANAGER`.
pub const SERVICE_ID: &str = "Secrets Manager";

/// The action that reads a secret's value, as `X-Amz-Target` names it.
pub const GET_SECRET_VALUE: &str = "secretsmanager.GetSecretValue";

/// The media type a request to Secrets Manager's JSON API is sent as.
pub const JSON_1_1: &str = "application/x-amz-json-1.1";

/// The most bytes of an answer that are read. A secret holds at most 65,536
/// bytes, which its answer writes escaped, six bytes for each at worst, or
/// in base64, beside an ARN, a name and a version of a few kilobytes at
/// most: 512 KiB holds the largest whole.
pub const MOST_ANSWER_BYTES: usize = 512 * 1024;

/// The most characters of what a refusal says that its error quotes. A
/// service's reason is a sentence; a page of HTML is not one.
pub const MOST_SAID: usize = 300;

/// The most bytes of a refusal that is no JSON that are read as UTF-8 to
/// make its excerpt, which reads ahead of its cut as `Quoted::excerpt`
/// does: a long page costs nothing.
const MOST_READ: usize = 4096;

/// The longest error type a refusal is named by.
const MOST_CODE: usize = 64;

/// How many characters a secret's id, a version's id and a stage are
/// written in, as `GetSecretValue` takes them.
const SECRET_ID: (usize, usize) = (1, 2048);
const VERSION_ID: (usize, usize) = (32, 64);
const VERSION_STAGE: (usize, usize) = (1, 256);

/// A request for a secret's value: the secret, by its ARN or its name, and
/// the version or the stage of it asked for, where one is.
///
/// Without either, Secrets Manager answers the version staged as
/// `AWSCURRENT`. None of it is a secret: an ARN names where a secret is,
/// and the answer holds the value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetSecretValue {
    id: String,
    version: Option<String>,
    stage: Option<String>,
}

impl GetSecretValue {
    /// A request for the current value of the secret `secret_id`, its ARN
    /// or its name. A secret in another account is asked for by its ARN.
    ///
    /// # Errors
    ///
    /// [`SecretsKind::Asked`] where `secret_id` is empty or longer than the
    /// 2048 characters Secrets Manager takes.
    pub fn new(secret_id: &str) -> Result<Self, SecretsError> {
        Ok(Self {
            id: within(secret_id, SECRET_ID)?,
            version: None,
            stage: None,
        })
    }

    /// The same request, for the version whose id is `version_id`.
    ///
    /// # Errors
    ///
    /// [`SecretsKind::Asked`] where `version_id` is shorter than 32
    /// characters or longer than 64, as no version's id is.
    pub fn with_version_id(self, version_id: &str) -> Result<Self, SecretsError> {
        Ok(Self {
            version: Some(within(version_id, VERSION_ID)?),
            ..self
        })
    }

    /// The same request, for the version staged as `version_stage`, such
    /// as `AWSPREVIOUS`. With a version's id as well, the two name one
    /// version, or Secrets Manager refuses the request.
    ///
    /// # Errors
    ///
    /// [`SecretsKind::Asked`] where `version_stage` is empty or longer than
    /// 256 characters.
    pub fn with_version_stage(self, version_stage: &str) -> Result<Self, SecretsError> {
        Ok(Self {
            stage: Some(within(version_stage, VERSION_STAGE)?),
            ..self
        })
    }

    /// The secret asked for, as it was given.
    #[must_use]
    pub fn secret_id(&self) -> &str {
        &self.id
    }

    /// The version asked for, where one is.
    #[must_use]
    pub fn version_id(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// The stage asked for, where one is.
    #[must_use]
    pub fn version_stage(&self) -> Option<&str> {
        self.stage.as_deref()
    }

    /// The body of the request: `SecretId`, then `VersionId` and
    /// `VersionStage` where they are asked for, as compact JSON.
    #[must_use]
    pub fn body(&self) -> String {
        let mut members = vec![("SecretId", New::String(&self.id))];
        if let Some(id) = &self.version {
            members.push(("VersionId", New::String(id)));
        }
        if let Some(stage) = &self.stage {
            members.push(("VersionStage", New::String(stage)));
        }
        New::Object(members).compact()
    }

    /// The request to Secrets Manager at `endpoint`, to be signed with a
    /// [`Signer`](crate::Signer) for [`SERVICE`] and sent.
    ///
    /// It is a `POST` to the endpoint's root, sent as [`JSON_1_1`] with its
    /// action in `X-Amz-Target`. It reads at most [`MOST_ANSWER_BYTES`] of
    /// the answer, and it may be sent again where it went unanswered: it
    /// reads, and changes nothing.
    #[must_use]
    pub fn request(&self, endpoint: &Endpoint) -> Request {
        Request::new(Method::Post, SecretText::plain(endpoint.at("/")))
            .header("Content-Type", SecretText::plain(JSON_1_1))
            .header("X-Amz-Target", SecretText::plain(GET_SECRET_VALUE))
            .body(self.body())
            .at_most(MOST_ANSWER_BYTES)
            .repeatable()
    }
}

/// `text`, where it is from `least` to `most` characters long.
fn within(text: &str, (least, most): (usize, usize)) -> Result<String, SecretsError> {
    let length = text.chars().count();
    if (least..=most).contains(&length) {
        Ok(text.to_owned())
    } else {
        Err(SecretsError::new(SecretsKind::Asked))
    }
}

/// A secret's value, as Secrets Manager answered it, and what it says of
/// the version it is.
///
/// The value is text or bytes, whichever the secret was given as, each a
/// [`Secret`] named by the secret's name, so its `Debug` shows neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretValue {
    arn: Option<String>,
    name: Option<String>,
    version_id: Option<String>,
    version_stages: Vec<String>,
    text: Option<Secret<String>>,
    binary: Option<Secret<Vec<u8>>>,
}

impl SecretValue {
    /// The value `response`, the answer to a [`GetSecretValue`], holds.
    /// The body it came in is wiped once it is read, whatever is read from
    /// it, and so is what was read on the way: what a string's escapes
    /// stand for is wiped with the document that read them, and a
    /// `SecretBinary` is decoded into room wiped where it is not base64.
    ///
    /// # Errors
    ///
    /// [`SecretsKind::Refused`] where the status is no success, named by
    /// the error's type where the answer names one, with what it said,
    /// withheld; [`SecretsKind::TooLong`] where the body of a success was
    /// dropped for being longer than the request reads, or is longer than
    /// [`MOST_ANSWER_BYTES`], naming the least of the two limits, the one
    /// that held; and [`SecretsKind::Malformed`] where it is no
    /// JSON object, names a member twice, holds a member of another type
    /// than Secrets Manager writes, a `SecretBinary` that is not base64, or
    /// no value at all.
    pub fn read(mut response: Response) -> Result<Self, SecretsError> {
        let read = answered(&response);
        if let Some(body) = response.body.as_mut() {
            body.zeroize();
        }
        read
    }

    /// The secret's ARN.
    #[must_use]
    pub fn arn(&self) -> Option<&str> {
        self.arn.as_deref()
    }

    /// The secret's name.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The id of the version answered.
    #[must_use]
    pub fn version_id(&self) -> Option<&str> {
        self.version_id.as_deref()
    }

    /// The stages the version answered is in, such as `AWSCURRENT`.
    #[must_use]
    pub fn version_stages(&self) -> &[String] {
        &self.version_stages
    }

    /// The value, where the secret was given as text, as the console gives
    /// every secret.
    #[must_use]
    pub const fn text(&self) -> Option<&Secret<String>> {
        self.text.as_ref()
    }

    /// The value, where the secret was given as bytes: its `SecretBinary`,
    /// read from the base64 it is answered in.
    #[must_use]
    pub const fn binary(&self) -> Option<&Secret<Vec<u8>>> {
        self.binary.as_ref()
    }

    /// The named values the text holds, as the console writes them: one
    /// JSON object of each name and its value. Each is a [`Secret`] named by
    /// its name, and what the text's escapes stand for is wiped once they
    /// are read.
    ///
    /// A string is its text. A number, `true` and `false` are their JSON
    /// text, as `5432` for the `port` of a database's credentials: AWS's
    /// own credentials for a database write the port as a number.
    ///
    /// # Errors
    ///
    /// [`SecretsKind::NotObject`] where the secret holds no text, or a text
    /// that is no JSON object, or one that names a member twice; and
    /// [`SecretsKind::NotText`] where a member's value is `null`, an array
    /// or an object, naming the first such member by its name and never a
    /// value.
    pub fn values(&self) -> Result<BTreeMap<String, Secret<String>>, SecretsError> {
        let not_object = || SecretsError::new(SecretsKind::NotObject);
        let text = self.text.as_ref().ok_or_else(not_object)?;
        let document = object(text.expose().as_bytes()).ok_or_else(not_object)?;
        // The document is an object, as `object` holds, so its children are
        // its members.
        document
            .root()
            .children()
            .map(|member| {
                let name = member.name();
                let value = match member.value() {
                    Value::String(value) => value.to_owned(),
                    Value::Number(written) => written.to_owned(),
                    Value::Bool(value) => value.to_string(),
                    Value::Null | Value::Array(_) | Value::Object(_) => {
                        return Err(SecretsError::not_text(name));
                    }
                };
                Ok((name.to_owned(), Secret::named(name, value)))
            })
            .collect()
    }
}

/// The value the answer `response` holds, its body left as it was.
fn answered(response: &Response) -> Result<SecretValue, SecretsError> {
    let body = response
        .body
        .as_deref()
        .filter(|body| body.len() <= MOST_ANSWER_BYTES);
    if !response.succeeded() {
        return Err(refusal(response.status, body));
    }
    let malformed = || SecretsError::new(SecretsKind::Malformed);
    let body =
        body.ok_or_else(|| SecretsError::from(TooLong::new(response.most.min(MOST_ANSWER_BYTES))))?;
    let document = object(body).ok_or_else(malformed)?;
    let root = document.root();
    let read = |name: &str| text(&root, name);
    let name = read("Name")?;
    let string = read("SecretString")?.map(|value| Secret::named_if(name, value));
    let binary = read("SecretBinary")?
        .map(|written| decoded(written).ok_or_else(malformed))
        .transpose()?
        .map(|bytes| Secret::named_if(name, bytes));
    if string.is_none() && binary.is_none() {
        return Err(malformed());
    }
    let stages = match member(&root, "VersionStages").map(|node| node.value()) {
        None => Vec::new(),
        Some(Value::Array(stages)) => stages
            .items()
            .map(|stage| stage.as_str().map(str::to_owned).ok_or_else(malformed))
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(malformed()),
    };
    Ok(SecretValue {
        arn: read("ARN")?.map(str::to_owned),
        name: name.map(str::to_owned),
        version_id: read("VersionId")?.map(str::to_owned),
        version_stages: stages,
        text: string,
        binary,
    })
}

/// The bytes `written` encodes in base64, decoded into room that is wiped
/// where the decoding fails partway, so that no part of a secret is left
/// behind; nothing where it is not base64.
fn decoded(written: &str) -> Option<Vec<u8>> {
    let mut bytes = Zeroizing::new(vec![0; decoded_base64_room(written.len())]);
    let length = decode_base64_into(written, &mut bytes)?;
    bytes.truncate(length);
    Some(std::mem::take(&mut *bytes))
}

/// The refusal `body` answered with `status` names: the type of its error,
/// after the `#` of a namespace where it has one, and what it said, read
/// from its `message`, or the body itself where it is no JSON, withheld
/// before it is cut to [`MOST_SAID`] characters.
fn refusal(status: u16, body: Option<&[u8]>) -> SecretsError {
    let refused = |answered| SecretsError {
        answered,
        ..SecretsError::new(SecretsKind::Refused)
    };
    let answered = Answered::of(status);
    let Some(body) = body.filter(|body| !body.is_empty()) else {
        return refused(answered);
    };
    let Some(document) = object(body) else {
        let read = body.get(..MOST_READ).unwrap_or(body);
        let said = Quoted::excerpt(&String::from_utf8_lossy(read), MOST_SAID);
        return refused(answered.saying(Some(said)));
    };
    let root = document.root();
    let named = |name: &str| member(&root, name).and_then(|node| node.as_str());
    // `com.amazonaws.secretsmanager#ResourceNotFoundException`
    let code = named("__type")
        .and_then(|kind| kind.rsplit('#').next())
        .filter(|kind| (1..=MOST_CODE).contains(&kind.len()))
        .filter(|kind| kind.bytes().all(|byte| byte.is_ascii_alphanumeric()));
    let said = named("message")
        .or_else(|| named("Message"))
        .map(|said| Quoted::excerpt(said, MOST_SAID));
    refused(answered.coded(code).saying(said))
}

/// `body`, read as one JSON object in which no member, at any depth, is
/// named twice, within [`MOST_ANSWER_BYTES`]; nothing where it is not one.
///
/// A member named twice is read as the first by some readers and the last
/// by others, so a document that has one means two things.
fn object(body: &[u8]) -> Option<Document<'_>> {
    let limits = lunarlight_json::Limits::default().bytes(MOST_ANSWER_BYTES);
    parse_object(body, &Options::new().limits(limits)).ok()
}

/// The text of the member `name` of `root`, where it has one.
///
/// # Errors
///
/// [`SecretsKind::Malformed`] where the member is there and is no string.
fn text<'a>(root: &Node<'a>, name: &str) -> Result<Option<&'a str>, SecretsError> {
    member(root, name)
        .map(|node| {
            node.as_str()
                .ok_or_else(|| SecretsError::new(SecretsKind::Malformed))
        })
        .transpose()
}

/// Why a secret was not asked for, or its answer not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SecretsKind {
    /// A secret's id, a version's id or a stage is of a length Secrets
    /// Manager does not take.
    Asked,
    /// Secrets Manager answered with a status that is no success.
    Refused,
    /// The answer is longer than is read.
    TooLong,
    /// The answer is not a secret's value as Secrets Manager writes one.
    Malformed,
    /// The secret holds no JSON object of names and their values, each
    /// name once.
    NotObject,
    /// A member of the secret's object holds `null`, an array or an object,
    /// where a value is text, a number, `true` or `false`.
    NotText,
}

impl SecretsKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Asked => "bad_request",
            Self::Refused => "refused",
            Self::TooLong => "too_long",
            Self::Malformed => "malformed",
            Self::NotObject => "not_an_object",
            Self::NotText => "not_text",
        }
    }
}

/// Why a secret was not asked for, or its answer not read: why, and for a
/// refusal the status, the error's type and what Secrets Manager said,
/// withheld; for a value that is not text, the name it is held under.
///
/// It never holds a secret's value: a refusal is told by what was said of
/// the request, and an answer that holds a secret by the name of a member
/// alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretsError {
    kind: SecretsKind,
    /// What Secrets Manager answered: the status, the error's type and
    /// what it said, and the limit an answer too long was read within, as
    /// every client of a service holds them.
    answered: Answered,
    name: Option<String>,
}

impl SecretsError {
    const fn new(kind: SecretsKind) -> Self {
        Self {
            kind,
            answered: Answered::NONE,
            name: None,
        }
    }

    fn not_text(name: &str) -> Self {
        Self {
            name: Some(name.to_owned()),
            ..Self::new(SecretsKind::NotText)
        }
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> SecretsKind {
        self.kind
    }

    /// The kind's name, as [`SecretsKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The status of a refusal.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        self.answered.status()
    }

    /// The type of error a refusal names, such as
    /// `ResourceNotFoundException` or `ThrottlingException`, where it names
    /// one of ASCII letters and digits.
    #[must_use]
    pub fn code(&self) -> Option<&str> {
        self.answered.code()
    }

    /// What a refusal said, at most [`MOST_SAID`] characters of it with
    /// every credential withheld.
    #[must_use]
    pub fn said(&self) -> Option<&Quoted> {
        self.answered.said()
    }

    /// The name of the member whose value is not text.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The most bytes of an answer that were read, where it was longer:
    /// the limit that held, the least of the request's as its client read
    /// it and [`MOST_ANSWER_BYTES`].
    #[must_use]
    pub fn most(&self) -> Option<usize> {
        self.answered.most()
    }
}

/// An answer longer than is read, named by the limit that held.
impl From<TooLong> for SecretsError {
    fn from(long: TooLong) -> Self {
        Self {
            answered: long.into(),
            ..Self::new(SecretsKind::TooLong)
        }
    }
}

impl fmt::Display for SecretsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            SecretsKind::Asked => f.write_str(
                "the secret is asked for with an id, a version or a stage of a length Secrets Manager does not take",
            ),
            SecretsKind::Refused => {
                f.write_str("Secrets Manager answered")?;
                if let Some(status) = self.answered.status() {
                    write!(f, " {status}")?;
                }
                if let Some(code) = self.answered.code() {
                    write!(f, ", {code}")?;
                }
                if let Some(said) = self.answered.said() {
                    write!(f, ": {said}")?;
                }
                Ok(())
            }
            SecretsKind::TooLong => {
                f.write_str("Secrets Manager's answer is longer than is read")?;
                self.answered
                    .too_long()
                    .map_or(Ok(()), |long| write!(f, "{}", long.clause()))
            }
            SecretsKind::Malformed => {
                f.write_str("Secrets Manager's answer is not a secret's value as it writes one")
            }
            SecretsKind::NotObject => f.write_str(
                "the secret holds no JSON object of names and their values, each named once",
            ),
            SecretsKind::NotText => write!(
                f,
                "the secret holds {} as something other than text, a number, true or false",
                self.name.as_deref().unwrap_or_default()
            ),
        }
    }
}

impl std::error::Error for SecretsError {}

#[cfg(test)]
mod tests;
