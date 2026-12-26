// Generated from a Moth application's contract. Edit the application, not this file.

//! The service's operations, over a transport of the caller's.

/// A request, as a transport sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Its method, in upper case.
    pub method: &'static str,
    /// The media type it accepts in its answer, which the transport sends
    /// as `accept`.
    pub accept: &'static str,
    /// Its path and its query, which the transport joins to the service's
    /// address.
    pub target: String,
    /// Its body, JSON, where it has one.
    pub body: Option<Vec<u8>>,
    /// The credential, where the operation is sent with one, which the
    /// transport sends in the header [`Credential::header`] names.
    pub credential: Option<Credential>,
    /// The key the request is named by, where the caller gave one, which the
    /// transport sends as `idempotency-key`.
    pub idempotency_key: Option<IdempotencyKey>,
}

/// The name of one request, by which the service carries it out once however
/// often it is sent. Make one for each request, keep it, and hand over the
/// same one to send that request again; another request has another.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    /// The key `text`, or none where no header carries it as it is: it is at
    /// most 255 printable ASCII characters and spaces, with no space at an
    /// end and no `"` first.
    pub fn new(text: impl Into<String>) -> Option<Self> {
        let text = text.into();
        let carried = !text.is_empty()
            && text.len() <= 255
            && text.bytes().all(|byte| matches!(byte, b' '..=b'~'))
            && !text.starts_with([' ', '"'])
            && !text.ends_with(' ');
        carried.then_some(Self(text))
    }

    /// A key of `bytes`, written as a random UUID. Draw them from a source
    /// nobody can guess, anew for each request, and keep the key for the
    /// retry.
    pub fn from_random(bytes: [u8; 16]) -> Self {
        let drawn = u128::from_be_bytes(bytes) & !(0b1111 << 76) & !(0b11 << 62);
        let mut text = String::with_capacity(36);
        for (at, digit) in format!("{:032x}", drawn | (0b0100 << 76) | (0b10 << 62)).char_indices() {
            if matches!(at, 8 | 12 | 16 | 20) {
                text.push('-');
            }
            text.push(digit);
        }
        Self(text)
    }

    /// The key, as its header writes it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An answer, as a transport received it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// Its status.
    pub status: u16,
    /// Each of its headers, by its name in lower case.
    pub headers: Vec<(String, String)>,
    /// Its body.
    pub body: Vec<u8>,
}

/// One place of a request's body that is off its type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidPlace {
    /// Its JSON Pointer in the body.
    pub pointer: String,
    /// The keyword of the type's schema it does not meet there.
    pub reason: String,
}

/// The places of a request's body that are off its type, as the problem
/// of a `422` names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid {
    /// Each place the answer names.
    pub errors: Vec<InvalidPlace>,
    /// Whether the body is off at more places than the answer names.
    pub cut: bool,
}

impl Answer {
    /// The places of the request's body that are off its type, where the
    /// answer's body is a problem that names them in `errors` and
    /// `errors_cut`, and none where it is not.
    #[must_use]
    pub fn invalid(&self) -> Option<Invalid> {
        let problem: ::serde_json::Value = ::serde_json::from_slice(&self.body).ok()?;
        let cut = problem.get("errors_cut")?.as_bool()?;
        let errors = problem.get("errors")?.as_array()?.iter().map(|place| {
            Some(InvalidPlace {
                pointer: place.get("pointer")?.as_str()?.to_owned(),
                reason: place.get("reason")?.as_str()?.to_owned(),
            })
        });
        Some(Invalid {
            errors: errors.collect::<Option<Vec<InvalidPlace>>>()?,
            cut,
        })
    }
}

/// What sends a request to the service and receives its answer: the
/// caller's HTTP client.
pub trait Transport {
    /// Why a request was not sent, or its answer not received.
    type Error;

    /// Sends `request`, with `accept` as it says, with
    /// `content-type: application/json` where it has a body, and with the
    /// header of its credential where it holds one, and of each other field
    /// that says one, and answers what the service answered.
    fn send(
        &self,
        request: Request,
    ) -> impl ::std::future::Future<Output = Result<Answer, Self::Error>> + Send;
}

/// Why an operation did not answer as it does.
#[derive(Debug)]
pub enum Error<E> {
    /// The transport did not send the request, or receive its answer.
    Transport(E),
    /// The service answered with a status that is not a success, and a
    /// body, a problem as RFC 9457 writes one.
    Status(Answer),
    /// A body was not written, or an answer not read, as JSON of its type.
    Json(::serde_json::Error),
    /// The service refused the request with a problem of a code the
    /// operation names, and its answer.
    Refused(Refusal, Answer),
}

impl<E: ::std::fmt::Display> ::std::fmt::Display for Error<E> {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "the request was not sent: {error}"),
            Self::Status(answer) => write!(f, "the service answered {}", answer.status),
            Self::Json(error) => write!(f, "the body is not JSON of its type: {error}"),
            Self::Refused(refusal, _) => write!(f, "the service refused the request: {}", refusal.code()),
        }
    }
}

impl<E: ::std::fmt::Debug + ::std::fmt::Display> ::std::error::Error for Error<E> {}

/// The service's operations, each sent through the transport it holds,
/// and with the credential it holds but a public one.
pub struct Client<T> {
    /// What sends each request.
    pub transport: T,
    /// The credential each operation but a public one is sent with, where
    /// the caller has one.
    pub credential: Option<Credential>,
}

/// A credential, which nothing prints: each operation but a public one
/// is sent with it, in the header [`header`](Self::header) names.
#[derive(Clone, PartialEq, Eq)]
pub struct Credential(String);

impl Credential {
    /// The credential `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The header it is sent in, and its value.
    pub fn header(&self) -> (&'static str, String) {
        ("x-token", self.0.clone())
    }
}

impl ::std::fmt::Debug for Credential {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        f.write_str("Credential([REDACTED])")
    }
}

/// An answer whose body the transport hands over unread, as it streams it.
#[derive(Debug)]
pub struct Opened<S> {
    /// Its status, a success.
    pub status: u16,
    /// Each of its headers, by its name in lower case.
    pub headers: Vec<(String, String)>,
    /// Its body, as the transport streams it.
    pub body: S,
}

impl<S> Opened<S> {
    /// Its content type, where the answer says it.
    pub fn content_type(&self) -> Option<String> {
        header_(&self.headers, "content-type")
    }

    /// The name of the file its body is, as its `content-disposition`
    /// gives it, where it does.
    pub fn file_name(&self) -> Option<String> {
        file_name_(&self.headers)
    }
}

/// What a transport that streams answers with: the answer of a success,
/// its body unread, or any other read whole.
pub type Opening<S> = Result<Opened<S>, Answer>;

/// A transport that also hands over the body of an answer unread, for an
/// operation that streams it.
pub trait Streams: Transport {
    /// The body of an answer, as the transport streams it.
    type Stream;

    /// Sends `request`, and answers a success with its body unread, and
    /// any other answer with its body read whole.
    fn open(
        &self,
        request: Request,
    ) -> impl ::std::future::Future<Output = Result<Opening<Self::Stream>, Self::Error>> + Send;
}

/// A stream of server-sent events, each one's data JSON of `E`, which
/// `serde_json` reads, handed over unread: how heartbeats and resuming are
/// read is the caller's own.
#[derive(Debug)]
pub struct Events<S, E> {
    /// The answer, whose body is the stream.
    pub opened: Opened<S>,
    event: ::std::marker::PhantomData<fn() -> E>,
}

/// A file the service answered with, held in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    /// Its name, as its `content-disposition` gives it, where it does.
    pub name: Option<String>,
    /// Its content type, where the answer says it.
    pub content_type: Option<String>,
    /// Its bytes.
    pub bytes: Vec<u8>,
}

impl<T: Transport> Client<T> {
    /// # Errors
    ///
    /// [`Error`] where the request was not sent, the service did not answer with a success, or a body was not JSON of its type.
    pub async fn show_note(&self, id: &str, version: Option<&str>) -> Result<super::types::Note, Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notes/");
        target_.push_str(&encoded_(id));
        query_(&mut target_, &[("version", version.as_slice())]);
        let request_ = Request {
            method: "GET",
            accept: "application/json",
            target: target_,
            body: None,
            credential: self.credential.clone(),
            idempotency_key: None,
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        if !(200..300).contains(&answer_.status) {
            return Err(Error::Status(answer_));
        }
        ::serde_json::from_slice(&answer_.body).map_err(Error::Json)
    }

    /// # Errors
    ///
    /// [`Error`] where the request was not sent, the service did not answer with a success, or a body was not JSON of its type.
    pub async fn write_note(&self, draft: &str, body: &super::types::NewNote) -> Result<super::types::Note, Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notes");
        query_(&mut target_, &[("draft", &[draft])]);
        ::serde::Serialize::serialize(body, FiniteBody).map_err(Error::Json)?;
        let body_ = ::serde_json::to_vec(body).map_err(Error::Json)?;
        let request_ = Request {
            method: "POST",
            accept: "application/json",
            target: target_,
            body: Some(body_),
            credential: self.credential.clone(),
            idempotency_key: None,
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        if !(200..300).contains(&answer_.status) {
            return Err(refused_(answer_, &[Refusal::NoteTaken]));
        }
        ::serde_json::from_slice(&answer_.body).map_err(Error::Json)
    }

    /// # Errors
    ///
    /// [`Error`] where the request was not sent, the service did not answer with a success, or a body was not JSON of its type.
    pub async fn forget_note(&self, id: &str) -> Result<(), Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notes/");
        target_.push_str(&encoded_(id));
        let request_ = Request {
            method: "DELETE",
            accept: "application/json",
            target: target_,
            body: None,
            credential: None,
            idempotency_key: None,
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        if !(200..300).contains(&answer_.status) {
            return Err(Error::Status(answer_));
        }
        Ok(())
    }

    /// # Errors
    ///
    /// [`Error`] where the request was not sent, the service did not answer with a success, or a body was not JSON of its type.
    pub async fn draw(&self, name: &str, body: &super::types::Shape) -> Result<(), Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/shapes/");
        target_.push_str(&encoded_(name));
        target_.push_str(":draw");
        ::serde::Serialize::serialize(body, FiniteBody).map_err(Error::Json)?;
        let body_ = ::serde_json::to_vec(body).map_err(Error::Json)?;
        let request_ = Request {
            method: "PUT",
            accept: "application/json",
            target: target_,
            body: Some(body_),
            credential: self.credential.clone(),
            idempotency_key: None,
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        if !(200..300).contains(&answer_.status) {
            return Err(Error::Status(answer_));
        }
        Ok(())
    }

    /// # Errors
    ///
    /// [`Error`] where the request was not sent, the service did not answer with a success, or a body was not JSON of its type.
    pub async fn show_shape(&self, name: &str) -> Result<super::types::Shape, Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/shapes/");
        target_.push_str(&encoded_(name));
        let request_ = Request {
            method: "GET",
            accept: "application/json",
            target: target_,
            body: None,
            credential: self.credential.clone(),
            idempotency_key: None,
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        if !(200..300).contains(&answer_.status) {
            return Err(Error::Status(answer_));
        }
        ::serde_json::from_slice(&answer_.body).map_err(Error::Json)
    }

    /// # Errors
    ///
    /// [`Error`] where the request was not sent, the service did not answer as the operation names, or a body was not JSON of its type.
    pub async fn archive_note(&self, id: &str) -> Result<ArchiveNoteAnswer, Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notes/");
        target_.push_str(&encoded_(id));
        target_.push_str("/archive");
        let request_ = Request {
            method: "POST",
            accept: "application/json",
            target: target_,
            body: None,
            credential: self.credential.clone(),
            idempotency_key: None,
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        match answer_.status {
            _ if problem_(&answer_) => Err(refused_(answer_, &[Refusal::NoteShipped, Refusal::NoteGone])),
            200 => ::serde_json::from_slice(&answer_.body).map(ArchiveNoteAnswer::Ok).map_err(Error::Json),
            202 => ::serde_json::from_slice(&answer_.body).map(ArchiveNoteAnswer::Accepted).map_err(Error::Json),
            204 => Ok(ArchiveNoteAnswer::NoContent),
            409 => ::serde_json::from_slice(&answer_.body).map(ArchiveNoteAnswer::Conflict).map_err(Error::Json),
            _ => Err(refused_(answer_, &[Refusal::NoteShipped, Refusal::NoteGone])),
        }
    }

    /// # Errors
    ///
    /// [`Error`] where the request was not sent, the service did not answer with a success, or a body was not JSON of its type.
    pub async fn find_notes(&self, tag: &[&str], not: &[&str]) -> Result<super::types::Note, Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notes");
        query_(&mut target_, &[("tag", tag), ("not", not)]);
        let request_ = Request {
            method: "GET",
            accept: "application/json",
            target: target_,
            body: None,
            credential: self.credential.clone(),
            idempotency_key: None,
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        if !(200..300).contains(&answer_.status) {
            return Err(Error::Status(answer_));
        }
        ::serde_json::from_slice(&answer_.body).map_err(Error::Json)
    }

    /// # Errors
    ///
    /// [`Error`] where the request was not sent, or the service did not answer with a success.
    pub async fn export_note(&self, id: &str) -> Result<Download, Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notes/");
        target_.push_str(&encoded_(id));
        target_.push_str("/export");
        let request_ = Request {
            method: "GET",
            accept: "*/*",
            target: target_,
            body: None,
            credential: self.credential.clone(),
            idempotency_key: None,
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        if !(200..300).contains(&answer_.status) {
            return Err(Error::Status(answer_));
        }
        Ok(Download {
            name: file_name_(&answer_.headers),
            content_type: header_(&answer_.headers, "content-type"),
            bytes: answer_.body,
        })
    }

    /// # Errors
    ///
    /// [`Error`] where the request was not sent, the service did not answer with a success, or a body was not JSON of its type.
    pub async fn list_notes(&self) -> Result<Vec<super::types::Note>, Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notebook");
        let request_ = Request {
            method: "GET",
            accept: "application/json",
            target: target_,
            body: None,
            credential: self.credential.clone(),
            idempotency_key: None,
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        if !(200..300).contains(&answer_.status) {
            return Err(Error::Status(answer_));
        }
        ::serde_json::from_slice(&answer_.body).map_err(Error::Json)
    }

    /// # Errors
    ///
    /// [`Error`] where the request was not sent, the service did not answer as the operation names, or a body was not JSON of its type.
    pub async fn replace_notes(&self, body: &[super::types::NewNote]) -> Result<ReplaceNotesAnswer, Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notebook");
        ::serde::Serialize::serialize(body, FiniteBody).map_err(Error::Json)?;
        let body_ = ::serde_json::to_vec(body).map_err(Error::Json)?;
        let request_ = Request {
            method: "PUT",
            accept: "application/json",
            target: target_,
            body: Some(body_),
            credential: self.credential.clone(),
            idempotency_key: None,
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        match answer_.status {
            200 => ::serde_json::from_slice(&answer_.body).map(ReplaceNotesAnswer::Ok).map_err(Error::Json),
            202 => Ok(ReplaceNotesAnswer::Accepted),
            _ => Err(Error::Status(answer_)),
        }
    }

    /// # Errors
    ///
    /// [`Error`] where the request was not sent, or the service did not answer with a success.
    pub async fn show_picture(&self, id: &str) -> Result<Download, Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notes/");
        target_.push_str(&encoded_(id));
        target_.push_str("/picture");
        let request_ = Request {
            method: "GET",
            accept: "image/png",
            target: target_,
            body: None,
            credential: self.credential.clone(),
            idempotency_key: None,
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        if !(200..300).contains(&answer_.status) {
            return Err(Error::Status(answer_));
        }
        Ok(Download {
            name: file_name_(&answer_.headers),
            content_type: header_(&answer_.headers, "content-type"),
            bytes: answer_.body,
        })
    }

    /// The key names the request, so that it is carried out once: keep it, and hand over the same one to send the request again.
    ///
    /// # Errors
    ///
    /// [`Error`] where the request was not sent, the service did not answer with a success, or a body was not JSON of its type.
    pub async fn ship_note(&self, id: &str, idempotency_key: &IdempotencyKey) -> Result<(), Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notes/");
        target_.push_str(&encoded_(id));
        target_.push_str("/ship");
        let request_ = Request {
            method: "POST",
            accept: "application/json",
            target: target_,
            body: None,
            credential: self.credential.clone(),
            idempotency_key: Some(idempotency_key.clone()),
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        if !(200..300).contains(&answer_.status) {
            return Err(Error::Status(answer_));
        }
        Ok(())
    }

    /// Copies a note.
    ///
    /// A key names the request, so that it is carried out once: keep it, and hand over the same one to send the request again. A request without one is carried out each time it is sent.
    ///
    /// # Errors
    ///
    /// [`Error`] where the request was not sent, the service did not answer with a success, or a body was not JSON of its type.
    pub async fn copy_note(&self, id: &str, to: Option<&str>, idempotency_key: Option<&IdempotencyKey>) -> Result<super::types::Note, Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notes/");
        target_.push_str(&encoded_(id));
        target_.push_str("/copy");
        query_(&mut target_, &[("to", to.as_slice())]);
        let request_ = Request {
            method: "POST",
            accept: "application/json",
            target: target_,
            body: None,
            credential: self.credential.clone(),
            idempotency_key: idempotency_key.cloned(),
        };
        let answer_ = self.transport.send(request_).await.map_err(Error::Transport)?;
        if !(200..300).contains(&answer_.status) {
            return Err(Error::Status(answer_));
        }
        ::serde_json::from_slice(&answer_.body).map_err(Error::Json)
    }
}

impl<T: Streams> Client<T> {
    /// # Errors
    ///
    /// [`Error`] where the request was not sent, or the service did not answer with a success.
    pub async fn follow_note(&self, id: &str) -> Result<Events<T::Stream, super::types::Note>, Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notes/");
        target_.push_str(&encoded_(id));
        target_.push_str("/events");
        let request_ = Request {
            method: "GET",
            accept: "text/event-stream",
            target: target_,
            body: None,
            credential: self.credential.clone(),
            idempotency_key: None,
        };
        let opened_ = self.transport.open(request_).await.map_err(Error::Transport)?;
        match opened_ {
            Ok(opened) => Ok(Events { opened, event: ::std::marker::PhantomData }),
            Err(answer_) => Err(refused_(answer_, &[Refusal::NoteGone])),
        }
    }

    /// # Errors
    ///
    /// [`Error`] where the request was not sent, or the service did not answer with a success.
    pub async fn download_note(&self, id: &str) -> Result<Opened<T::Stream>, Error<T::Error>> {
        let mut target_ = String::new();
        target_.push_str("/notes/");
        target_.push_str(&encoded_(id));
        target_.push_str("/download");
        let request_ = Request {
            method: "GET",
            accept: "*/*",
            target: target_,
            body: None,
            credential: self.credential.clone(),
            idempotency_key: None,
        };
        let opened_ = self.transport.open(request_).await.map_err(Error::Transport)?;
        match opened_ {
            Ok(opened) => Ok(opened),
            Err(answer_) => Err(Error::Status(answer_)),
        }
    }
}

/// What `archive_note` answers with: a variant for each status it answers on.
#[derive(Debug, Clone, PartialEq)]
pub enum ArchiveNoteAnswer {
    /// Answered on `200`.
    Ok(super::types::Note),
    /// Answered on `202`.
    Accepted(super::types::Owner),
    /// Answered on `204`.
    NoContent,
    /// Answered on `409`.
    Conflict(super::types::Note),
}

/// What `replace_notes` answers with: a variant for each status it answers on.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplaceNotesAnswer {
    /// Answered on `200`.
    Ok(Vec<super::types::Note>),
    /// Answered on `202`.
    Accepted,
}

/// Each problem an operation of the service names, by its code, which an
/// [`Error::Refused`] holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(clippy::enum_variant_names)]
pub enum Refusal {
    /// `NOTE_TAKEN`.
    NoteTaken,
    /// `NOTE_SHIPPED`.
    NoteShipped,
    /// `NOTE_GONE`.
    NoteGone,
}

impl Refusal {
    /// Its code, as the problem says it.
    pub const fn code(self) -> &'static str {
        match self {
            Self::NoteTaken => "NOTE_TAKEN",
            Self::NoteShipped => "NOTE_SHIPPED",
            Self::NoteGone => "NOTE_GONE",
        }
    }
}

/// The error of `answer`, which is not a success the operation names: the
/// refusal among `named` its problem's `code` says, where its status is an
/// error's, and its status otherwise.
fn refused_<E>(answer: Answer, named: &[Refusal]) -> Error<E> {
    let code = ::serde_json::from_slice::<::serde_json::Value>(&answer.body)
        .ok()
        .and_then(|problem| problem.get("code")?.as_str().map(str::to_owned));
    let refusal = named
        .iter()
        .find(|refusal| answer.status >= 400 && code.as_deref() == Some(refusal.code()));
    match refusal {
        Some(refusal) => Error::Refused(*refusal, answer),
        None => Error::Status(answer),
    }
}

/// Whether `answer` is a problem, as RFC 9457 writes one, by its content
/// type: an error, though its status is one the operation answers on.
fn problem_(answer: &Answer) -> bool {
    answer.headers.iter().any(|(name, value)| {
        let value = value.trim_start().to_ascii_lowercase();
        name.eq_ignore_ascii_case("content-type") && value.starts_with("application/problem+json")
    })
}

/// The value of the header `name` among `headers`, where one is there.
fn header_(headers: &[(String, String)], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|(each, _)| each.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.clone())
}

/// The name of a file, as the header `content-disposition` among `headers`
/// gives it: `filename*`, in UTF-8 and escaped as RFC 8187 writes it,
/// before `filename`.
fn file_name_(headers: &[(String, String)]) -> Option<String> {
    let disposition = header_(headers, "content-disposition")?;
    let parameter = |key: &str| {
        disposition.split(';').find_map(|part| {
            let (name, value) = part.split_once('=')?;
            name.trim().eq_ignore_ascii_case(key).then(|| value.trim().to_owned())
        })
    };
    let escaped = parameter("filename*").and_then(|value| {
        let (charset, escaped) = value.split_once("''")?;
        charset.eq_ignore_ascii_case("utf-8").then(|| unescaped_(escaped))?
    });
    escaped.or_else(|| parameter("filename").map(|value| value.trim_matches('"').to_owned()))
}

/// `escaped`, each `%` and two hex digits in it the byte they write, read
/// as UTF-8, where it is.
fn unescaped_(escaped: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut rest = escaped.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let high = char::from(rest.next()?).to_digit(16)?;
            let low = char::from(rest.next()?).to_digit(16)?;
            bytes.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

/// `value` as a path's segment or a query's value holds it as itself:
/// every byte of it but a letter, a digit and `-._~` escaped.
fn encoded_(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            for digit in [byte >> 4, byte & 15] {
                if let Some(written) = HEX.get(usize::from(digit)) {
                    encoded.push(char::from(*written));
                }
            }
        }
    }
    encoded
}

/// `target` with each value of `pairs` that is given, as a query: each a
/// pair of its own.
fn query_(target: &mut String, pairs: &[(&str, &[&str])]) {
    let mut first = true;
    for (name, values) in pairs {
        for value in *values {
            target.push(if first { '?' } else { '&' });
            target.push_str(&encoded_(name));
            target.push('=');
            target.push_str(&encoded_(value));
            first = false;
        }
    }
}

/// What a body is checked with before it is written: a number that is not
/// finite is refused, as JSON has no way to write one and `serde_json`
/// writes `null` in its place.
#[derive(Clone, Copy)]
struct FiniteBody;

impl FiniteBody {
    fn number(value: f64) -> Result<(), ::serde_json::Error> {
        if value.is_finite() {
            Ok(())
        } else {
            Err(<::serde_json::Error as ::serde::ser::Error>::custom(
                "a number of the body is not finite",
            ))
        }
    }
}

impl ::serde::Serializer for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;
    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Self;
    type SerializeStruct = Self;
    type SerializeStructVariant = Self;

    fn serialize_bool(self, _: bool) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_i8(self, _: i8) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_i16(self, _: i16) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_i32(self, _: i32) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_i64(self, _: i64) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_u8(self, _: u8) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_u16(self, _: u16) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_u32(self, _: u32) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_u64(self, _: u64) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_f32(self, value: f32) -> Result<(), Self::Error> {
        Self::number(f64::from(value))
    }
    fn serialize_f64(self, value: f64) -> Result<(), Self::Error> {
        Self::number(value)
    }
    fn serialize_char(self, _: char) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_str(self, _: &str) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_bytes(self, _: &[u8]) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_none(self) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_some<T: ?Sized + ::serde::Serialize>(self, value: &T) -> Result<(), Self::Error> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_unit_variant(self, _: &'static str, _: u32, _: &'static str) -> Result<(), Self::Error> {
        Ok(())
    }
    fn serialize_newtype_struct<T: ?Sized + ::serde::Serialize>(self, _: &'static str, value: &T) -> Result<(), Self::Error> {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: ?Sized + ::serde::Serialize>(self, _: &'static str, _: u32, _: &'static str, value: &T) -> Result<(), Self::Error> {
        value.serialize(self)
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Self, Self::Error> {
        Ok(self)
    }
    fn serialize_tuple(self, _: usize) -> Result<Self, Self::Error> {
        Ok(self)
    }
    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Self, Self::Error> {
        Ok(self)
    }
    fn serialize_tuple_variant(self, _: &'static str, _: u32, _: &'static str, _: usize) -> Result<Self, Self::Error> {
        Ok(self)
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Self, Self::Error> {
        Ok(self)
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Self, Self::Error> {
        Ok(self)
    }
    fn serialize_struct_variant(self, _: &'static str, _: u32, _: &'static str, _: usize) -> Result<Self, Self::Error> {
        Ok(self)
    }
}

impl ::serde::ser::SerializeSeq for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_element<T: ?Sized + ::serde::Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ::serde::ser::SerializeTuple for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_element<T: ?Sized + ::serde::Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ::serde::ser::SerializeTupleStruct for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_field<T: ?Sized + ::serde::Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ::serde::ser::SerializeTupleVariant for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_field<T: ?Sized + ::serde::Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ::serde::ser::SerializeMap for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_key<T: ?Sized + ::serde::Serialize>(&mut self, key: &T) -> Result<(), Self::Error> {
        key.serialize(*self)
    }
    fn serialize_value<T: ?Sized + ::serde::Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ::serde::ser::SerializeStruct for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_field<T: ?Sized + ::serde::Serialize>(&mut self, _: &'static str, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ::serde::ser::SerializeStructVariant for FiniteBody {
    type Ok = ();
    type Error = ::serde_json::Error;

    fn serialize_field<T: ?Sized + ::serde::Serialize>(&mut self, _: &'static str, value: &T) -> Result<(), Self::Error> {
        value.serialize(*self)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}
