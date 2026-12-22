//! A client in Rust: `mod.rs`, which declares the client and the types,
//! and `client.rs`, the operations over a transport of the caller's.
//!
//! The client's own locals and helpers are named with a `_` after them,
//! `target_` and `encoded_`: a parameter's name only ends in one where
//! Rust keeps the word, as `self_`, and none of these is a word Rust
//! keeps, so no parameter hides one, and none starts with `_`, which a
//! linter reads as a name left unused.

use lunarlight_codegen::{Casing, Language, Place, Writer};

use super::{Answered, Call, HEADER, Piece, Source, literal, named};
use crate::carrier::Carrier;
use crate::operation::{Held, Refusal};

/// What `client.rs` holds before its operations: the request, the answer,
/// the transport, the error and the client.
const REQUEST: &str = r"/// A request, as a transport sends it.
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
    pub body: Option<Vec<u8>>,";

/// The field of a request of a guarded contract: its credential.
const REQUEST_CREDENTIAL: &str = r"    /// The credential, where the operation is sent with one, which the
    /// transport sends in the header [`Credential::header`] names.
    pub credential: Option<Credential>,";

/// What `client.rs` holds after the request and before its operations: the
/// answer, the transport and the error.
const OPENING: &str = r#"/// An answer, as a transport received it.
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
    /// header of its credential where it holds one, and answers what the
    /// service answered.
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
}

impl<E: ::std::fmt::Display> ::std::fmt::Display for Error<E> {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "the request was not sent: {error}"),
            Self::Status(answer) => write!(f, "the service answered {}", answer.status),
            Self::Json(error) => write!(f, "the body is not JSON of its type: {error}"),
        }
    }
}

impl<E: ::std::fmt::Debug + ::std::fmt::Display> ::std::error::Error for Error<E> {}"#;

/// The variant of the error that ends its list, after which a refusal's
/// is written.
const JSON_VARIANT: &str = "    Json(::serde_json::Error),";

/// The variant of the error of a refusal.
const REFUSED_VARIANT: &str = r"    /// The service refused the request with a problem of a code the
    /// operation names, and its answer.
    Refused(Refusal, Answer),";

/// What the error says of a body that is not JSON of its type, after which
/// what it says of a refusal is written.
const JSON_SAID: &str =
    r#"            Self::Json(error) => write!(f, "the body is not JSON of its type: {error}"),"#;

/// What the error says of a refusal.
const REFUSED_SAID: &str = r#"            Self::Refused(refusal, _) => write!(f, "the service refused the request: {}", refusal.code()),"#;

/// What a client of an operation that answers with a file in memory
/// writes: the file.
const DOWNLOAD: &str = r"/// A file the service answered with, held in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    /// Its name, as its `content-disposition` gives it, where it does.
    pub name: Option<String>,
    /// Its content type, where the answer says it.
    pub content_type: Option<String>,
    /// Its bytes.
    pub bytes: Vec<u8>,
}";

/// What a client of an operation that streams its answer or answers with
/// a file writes: how it reads a header and the name of a file.
const HEADERS: &str = r#"/// The value of the header `name` among `headers`, where one is there.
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
}"#;

/// What a client of an operation that streams its answer writes: the
/// answer it hands over unread, and the transport that streams one.
const STREAMS: &str = r#"/// An answer whose body the transport hands over unread, as it streams it.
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
}"#;

/// What a client of an operation that answers with a stream of events
/// writes: the stream.
const EVENTS: &str = r"/// A stream of server-sent events, each one's data JSON of `E`, which
/// `serde_json` reads, handed over unread: how heartbeats and resuming are
/// read is the caller's own.
#[derive(Debug)]
pub struct Events<S, E> {
    /// The answer, whose body is the stream.
    pub opened: Opened<S>,
    event: ::std::marker::PhantomData<fn() -> E>,
}";

/// The function that tells a refusal an operation names from any other
/// error.
const REFUSED: &str = r#"/// The error of `answer`, which is not a success the operation names: the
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
}"#;

/// The client of a contract of no credential.
const CLIENT: &str = r"/// The service's operations, each sent through the transport it holds.
pub struct Client<T>(pub T);";

/// The client of a guarded contract.
const GUARDED_CLIENT: &str = r"/// The service's operations, each sent through the transport it holds,
/// and with the credential it holds but a public one.
pub struct Client<T> {
    /// What sends each request.
    pub transport: T,
    /// The credential each operation but a public one is sent with, where
    /// the caller has one.
    pub credential: Option<Credential>,
}";

/// The credential of a guarded contract, before what it is sent as.
const CREDENTIAL: &str = r"/// A credential, which nothing prints: each operation but a public one
/// is sent with it, in the header [`header`](Self::header) names.
#[derive(Clone, PartialEq, Eq)]
pub struct Credential(String);

impl Credential {
    /// The credential `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The header it is sent in, and its value.";

/// The credential's redacting `Debug`.
const CREDENTIAL_DEBUG: &str = r#"impl ::std::fmt::Debug for Credential {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        f.write_str("Credential([REDACTED])")
    }
}"#;

/// The function that writes a value of a path or a query.
const ENCODED: &str = r#"/// `value` as a path's segment or a query's value holds it as itself:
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
}"#;

/// The function that writes a query.
const QUERY: &str = r"/// `target` with each value of `pairs` that is given, as a query: each a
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
}";

/// The checker of a body's numbers, which `serde_json` would write as
/// `null` where one is not finite.
const FINITE: &str = r#"/// What a body is checked with before it is written: a number that is not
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
}"#;

/// What each operation's doc says of its errors.
const ERRORS: &str = "# Errors\n\n[`Error`] where the request was not sent, the service did not answer with a success, or a body was not JSON of its type.";

/// What the doc of an operation that streams its answer says of its
/// errors.
const ERRORS_OF_A_STREAM: &str = "# Errors\n\n[`Error`] where the request was not sent, or the service did not answer with a success.";

/// What the doc of an operation of several successes says of its errors.
const ERRORS_OF_SEVERAL: &str = "# Errors\n\n[`Error`] where the request was not sent, the service did not answer with a success the operation names, or a body was not JSON of its type.";

/// The reason RFC 9110 and the IANA registry give each status of success,
/// as words a variant is named by.
const REASONS: [(u16, &str); 10] = [
    (200, "ok"),
    (201, "created"),
    (202, "accepted"),
    (203, "non authoritative information"),
    (204, "no content"),
    (205, "reset content"),
    (206, "partial content"),
    (207, "multi status"),
    (208, "already reported"),
    (226, "im used"),
];

/// The files of the client of `calls`: `mod.rs` and `client.rs`, and
/// `types/mod.rs` where `untyped`, the contract naming no type; sent with
/// a credential as `carrier` says where the contract has one.
pub(super) fn files(
    calls: &[Call<'_>],
    untyped: bool,
    carrier: Option<&Carrier>,
    refused: &[&Refusal],
) -> Vec<Source> {
    let mut module = Writer::new(Language::Rust);
    module.comment(HEADER);
    module.blank();
    module.line("pub mod client;");
    module.line("pub mod types;");
    let mut client = Writer::new(Language::Rust);
    client.comment(HEADER);
    client.blank();
    client.module_doc("The service's operations, over a transport of the caller's.");
    client.blank();
    opening(&mut client, carrier, !refused.is_empty());
    let encoded = calls
        .iter()
        .any(|call| call.queried() || !call.path.is_empty());
    let queried = calls.iter().any(Call::queried);
    let sent = calls.iter().any(|call| call.operation.body.is_some());
    let (streamed, read): (Vec<&Call<'_>>, Vec<&Call<'_>>) =
        calls.iter().partition(|call| call.streamed());
    if !streamed.is_empty() {
        client.blank();
        client.line(STREAMS);
    }
    if calls.iter().any(|call| call.events().is_some()) {
        client.blank();
        client.line(EVENTS);
    }
    if calls.iter().any(|call| call.file() == Some(Held::Memory)) {
        client.blank();
        client.line(DOWNLOAD);
    }
    for (bound, calls) in [("Transport", read), ("Streams", streamed)] {
        if calls.is_empty() {
            continue;
        }
        client.blank();
        client.open(&format!("impl<T: {bound}> Client<T> {{"));
        for (index, call) in calls.into_iter().enumerate() {
            if index > 0 {
                client.blank();
            }
            let sent = carrier.map(|_| {
                if call.guarded {
                    "credential: self.credential.clone(),"
                } else {
                    "credential: None,"
                }
            });
            operation(&mut client, call, sent);
        }
        client.close("}");
    }
    for call in calls.iter().filter(|call| call.single().is_none()) {
        client.blank();
        answers(&mut client, call);
    }
    if !refused.is_empty() {
        client.blank();
        refusals(&mut client, refused);
        client.blank();
        client.line(REFUSED);
    }
    if calls
        .iter()
        .any(|call| call.streamed() || call.file().is_some())
    {
        client.blank();
        client.line(HEADERS);
    }
    if encoded {
        client.blank();
        client.line(ENCODED);
    }
    if queried {
        client.blank();
        client.line(QUERY);
    }
    if sent {
        client.blank();
        client.line(FINITE);
    }
    let mut files = vec![
        Source {
            path: "mod.rs".to_owned(),
            text: module.finish(),
        },
        Source {
            path: "client.rs".to_owned(),
            text: client.finish(),
        },
    ];
    if untyped {
        let mut types = Writer::new(Language::Rust);
        types.comment(HEADER);
        files.push(Source {
            path: "types/mod.rs".to_owned(),
            text: types.finish(),
        });
    }
    files
}

/// Writes what `client.rs` holds before its operations: the request, the
/// answer, the transport, the error, of a refusal where the contract
/// names one, and the client, and the credential where the contract has
/// one.
fn opening(writer: &mut Writer, carrier: Option<&Carrier>, refused: bool) {
    writer.line(REQUEST);
    if carrier.is_some() {
        writer.line(REQUEST_CREDENTIAL);
    }
    writer.line("}");
    writer.blank();
    if refused {
        writer.line(
            &OPENING
                .replace(JSON_VARIANT, &format!("{JSON_VARIANT}\n{REFUSED_VARIANT}"))
                .replace(JSON_SAID, &format!("{JSON_SAID}\n{REFUSED_SAID}")),
        );
    } else {
        writer.line(OPENING);
    }
    writer.blank();
    let Some(carrier) = carrier else {
        writer.line(CLIENT);
        return;
    };
    writer.line(GUARDED_CLIENT);
    writer.blank();
    writer.line(CREDENTIAL);
    writer.indent();
    writer.open("pub fn header(&self) -> (&'static str, String) {");
    let value = if carrier.is_bearer() {
        "format!(\"Bearer {}\", self.0)"
    } else {
        "self.0.clone()"
    };
    writer.line(&format!(
        "({}, {value})",
        literal(Language::Rust, carrier.header_name())
    ));
    writer.close("}");
    writer.dedent();
    writer.line("}");
    writer.blank();
    writer.line(CREDENTIAL_DEBUG);
}

/// The variant of `Refusal` of the code `code`.
fn refusal_variant(code: &str) -> String {
    named(Language::Rust, code, Casing::Pascal, Place::Member)
}

/// Writes `Refusal`, a variant for each of `refused`, and its codes.
fn refusals(writer: &mut Writer, refused: &[&Refusal]) {
    writer.doc("Each problem an operation of the service names, by its code, which an\n[`Error::Refused`] holds.");
    writer.line("#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]");
    // The codes of one service often start with one word, `NOTE_TAKEN` and
    // `NOTE_GONE`, which clippy reads as a prefix that each variant repeats.
    writer.line("#[allow(clippy::enum_variant_names)]");
    writer.open("pub enum Refusal {");
    for refusal in refused {
        writer.doc(&format!("`{}`.", refusal.code));
        writer.line(&format!("{},", refusal_variant(&refusal.code)));
    }
    writer.close("}");
    writer.blank();
    writer.open("impl Refusal {");
    writer.doc("Its code, as the problem says it.");
    writer.open("pub const fn code(self) -> &'static str {");
    writer.open("match self {");
    for refusal in refused {
        writer.line(&format!(
            "Self::{} => {},",
            refusal_variant(&refusal.code),
            literal(Language::Rust, &refusal.code)
        ));
    }
    writer.close("}");
    writer.close("}");
    writer.close("}");
}

/// A name of the contract as a Rust variable.
fn variable(name: &str) -> String {
    named(Language::Rust, name, Casing::Snake, Place::Variable)
}

/// The name of the enum of what `call` answers with, where it succeeds on
/// several statuses.
fn answers_name(call: &Call<'_>) -> String {
    let name = format!("{} answer", call.operation.name);
    named(Language::Rust, &name, Casing::Pascal, Place::Type)
}

/// The variant of the enum of an operation's answers that `answered` is,
/// named by the reason of its status.
fn variant(answered: &Answered<'_>) -> String {
    let status = answered.status;
    let reason = REASONS
        .iter()
        .find(|(code, _)| *code == status)
        .map_or_else(
            || format!("status {status}"),
            |(_, reason)| (*reason).to_owned(),
        );
    named(Language::Rust, &reason, Casing::Pascal, Place::Type)
}

/// Writes the enum of what `call` answers with, a variant for each status.
fn answers(writer: &mut Writer, call: &Call<'_>) {
    let function = named(
        Language::Rust,
        &call.operation.name,
        Casing::Snake,
        Place::Member,
    );
    writer.doc(&format!(
        "What `{function}` answers with: a variant for each status it succeeds on."
    ));
    writer.line("#[derive(Debug, Clone, PartialEq)]");
    writer.open(&format!("pub enum {} {{", answers_name(call)));
    for answered in &call.answers {
        writer.doc(&format!("Answered on `{}`.", answered.status));
        let variant = variant(answered);
        let line = match &answered.answer {
            Some((_, answer)) => format!("{variant}(super::types::{answer}),"),
            None => format!("{variant},"),
        };
        writer.line(&line);
    }
    writer.close("}");
}

/// Writes the target of the request of `call`: its path, each parameter
/// of it encoded, and its query where it has one.
fn target(writer: &mut Writer, call: &Call<'_>) {
    writer.line("let mut target_ = String::new();");
    for piece in &call.pieces {
        let pushed = match piece {
            Piece::Text(text) => literal(Language::Rust, text),
            Piece::Parameter(name) => format!("&encoded_({})", variable(name)),
        };
        writer.line(&format!("target_.push_str({pushed});"));
    }
    if call.queried() {
        let pairs: Vec<String> = call
            .queries()
            .map(|name| {
                let value = variable(name);
                let value = if call.repeated(name) {
                    value
                } else if call.required.contains(&name) {
                    format!("&[{value}]")
                } else {
                    format!("{value}.as_slice()")
                };
                format!("({}, {value})", literal(Language::Rust, name))
            })
            .collect();
        writer.line(&format!("query_(&mut target_, &[{}]);", pairs.join(", ")));
    }
}

/// Writes what the function of `call` does with its request: it sends it
/// through the client's `transport`, and answers what the service did, a
/// stream handed over unread, a file, or what [`returned`] reads.
fn received(writer: &mut Writer, call: &Call<'_>, transport: &str) {
    if call.streamed() {
        writer.line(&format!(
            "let opened_ = self.{transport}.open(request_).await.map_err(Error::Transport)?;"
        ));
        writer.open("match opened_ {");
        writer.line(if call.events().is_some() {
            "Ok(opened) => Ok(Events { opened, event: ::std::marker::PhantomData }),"
        } else {
            "Ok(opened) => Ok(opened),"
        });
        writer.line(&format!("Err(answer_) => Err({}),", failed(call)));
        writer.close("}");
    } else {
        writer.line(&format!(
            "let answer_ = self.{transport}.send(request_).await.map_err(Error::Transport)?;"
        ));
        if call.file().is_some() {
            writer.open("if !(200..300).contains(&answer_.status) {");
            writer.line(&format!("return Err({});", failed(call)));
            writer.close("}");
            writer.open("Ok(Download {");
            writer.line("name: file_name_(&answer_.headers),");
            writer.line("content_type: header_(&answer_.headers, \"content-type\"),");
            writer.line("bytes: answer_.body,");
            writer.close("})");
        } else {
            returned(writer, call);
        }
    }
}

/// Writes the function of `call`, of a client that holds a credential
/// where `credential` is how its request takes it.
fn operation(writer: &mut Writer, call: &Call<'_>, credential: Option<&str>) {
    let operation = call.operation;
    let single = call.single();
    let errors = if call.events().is_some() || call.file().is_some() {
        ERRORS_OF_A_STREAM
    } else if single.is_some() {
        ERRORS
    } else {
        ERRORS_OF_SEVERAL
    };
    let doc = operation
        .doc
        .as_deref()
        .map_or_else(|| errors.to_owned(), |doc| format!("{doc}\n\n{errors}"));
    writer.doc(&doc);
    let typed = |name: &str, one: &str| {
        let ty = if call.repeated(name) { "&[&str]" } else { one };
        format!("{}: {ty}", variable(name))
    };
    let mut parameters: Vec<String> = call
        .path
        .iter()
        .chain(&call.required)
        .map(|name| typed(name, "&str"))
        .collect();
    if let Some(body) = &call.body {
        parameters.push(format!("body: &super::types::{body}"));
    }
    parameters.extend(call.optional.iter().map(|name| typed(name, "Option<&str>")));
    let answer = match (call.events(), single) {
        (Some((_, event)), _) => format!("Events<T::Stream, super::types::{event}>"),
        _ if call.file() == Some(Held::Stream) => "Opened<T::Stream>".to_owned(),
        _ if call.file() == Some(Held::Memory) => "Download".to_owned(),
        (None, Some(single)) => single.answer.as_ref().map_or_else(
            || "()".to_owned(),
            |(_, answer)| format!("super::types::{answer}"),
        ),
        (None, None) => answers_name(call),
    };
    let name = named(
        Language::Rust,
        &operation.name,
        Casing::Snake,
        Place::Member,
    );
    let mut signature = vec!["&self".to_owned()];
    signature.extend(parameters);
    writer.open(&format!(
        "pub async fn {name}({}) -> Result<{answer}, Error<T::Error>> {{",
        signature.join(", ")
    ));
    target(writer, call);
    let body = if operation.body.is_some() {
        writer.line("::serde::Serialize::serialize(body, FiniteBody).map_err(Error::Json)?;");
        writer.line("let body_ = ::serde_json::to_vec(body).map_err(Error::Json)?;");
        "Some(body_)"
    } else {
        "None"
    };
    writer.open("let request_ = Request {");
    writer.line(&format!(
        "method: {},",
        literal(Language::Rust, operation.method.as_str())
    ));
    writer.line(&format!(
        "accept: {},",
        literal(Language::Rust, call.accept())
    ));
    writer.line("target: target_,");
    writer.line(&format!("body: {body},"));
    if let Some(credential) = credential {
        writer.line(credential);
    }
    writer.close("};");
    let transport = if credential.is_some() {
        "transport"
    } else {
        "0"
    };
    received(writer, call, transport);
    writer.close("}");
}

/// The error of `answer_`, an answer of `call` that is not a success it
/// names: of the refusal its problem says, where the operation names any,
/// and of its status otherwise.
fn failed(call: &Call<'_>) -> String {
    let refusals = &call.operation.refusals;
    if refusals.is_empty() {
        return "Error::Status(answer_)".to_owned();
    }
    let named: Vec<String> = refusals
        .iter()
        .map(|refusal| format!("Refusal::{}", refusal_variant(&refusal.code)))
        .collect();
    format!("refused_(answer_, &[{}])", named.join(", "))
}

/// Writes what the function of `call` returns, from `answer_`: its body as
/// the type it answers with on any success where it has one, and the
/// variant of the status it answered on where it has several.
fn returned(writer: &mut Writer, call: &Call<'_>) {
    let failed = failed(call);
    if let Some(single) = call.single() {
        writer.open("if !(200..300).contains(&answer_.status) {");
        writer.line(&format!("return Err({failed});"));
        writer.close("}");
        if single.answer.is_some() {
            writer.line("::serde_json::from_slice(&answer_.body).map_err(Error::Json)");
        } else {
            writer.line("Ok(())");
        }
        return;
    }
    let answers = answers_name(call);
    writer.open("match answer_.status {");
    for answered in &call.answers {
        let variant = format!("{answers}::{}", variant(answered));
        let read = if answered.answer.is_some() {
            format!("::serde_json::from_slice(&answer_.body).map({variant}).map_err(Error::Json)")
        } else {
            format!("Ok({variant})")
        };
        writer.line(&format!("{} => {read},", answered.status));
    }
    writer.line(&format!("_ => Err({failed}),"));
    writer.close("}");
}
