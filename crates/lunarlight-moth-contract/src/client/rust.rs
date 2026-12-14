//! A client in Rust: `mod.rs`, which declares the client and the types,
//! and `client.rs`, the operations over a transport of the caller's.

use lunarlight_codegen::{Casing, Language, Place, Writer};

use super::{Call, HEADER, Piece, Source, literal, named};

/// What `client.rs` holds before its operations: the request, the answer,
/// the transport, the error and the client.
const OPENING: &str = r#"/// A request, as a transport sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Its method, in upper case.
    pub method: &'static str,
    /// Its path and its query, which the transport joins to the service's
    /// address.
    pub target: String,
    /// Its body, JSON, where it has one.
    pub body: Option<Vec<u8>>,
}

/// An answer, as a transport received it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// Its status.
    pub status: u16,
    /// Its body.
    pub body: Vec<u8>,
}

/// What sends a request to the service and receives its answer: the
/// caller's HTTP client.
pub trait Transport {
    /// Why a request was not sent, or its answer not received.
    type Error;

    /// Sends `request`, with `accept: application/json`, and with
    /// `content-type: application/json` where it has a body, and answers
    /// what the service answered.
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

impl<E: ::std::fmt::Debug + ::std::fmt::Display> ::std::error::Error for Error<E> {}

/// The service's operations, each sent through the transport it holds.
pub struct Client<T>(pub T);"#;

/// The function that writes a value of a path or a query.
const ENCODED: &str = r#"/// `value` as a path's segment or a query's value holds it as itself:
/// every byte of it but a letter, a digit and `-._~` escaped.
fn _encoded(value: &str) -> String {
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
const QUERY: &str = r"/// `target` with each value of `pairs` that is given, as a query.
fn _query(target: &mut String, pairs: &[(&str, Option<&str>)]) {
    let mut first = true;
    for (name, value) in pairs {
        if let Some(value) = value {
            target.push(if first { '?' } else { '&' });
            target.push_str(&_encoded(name));
            target.push('=');
            target.push_str(&_encoded(value));
            first = false;
        }
    }
}";

/// What each operation's doc says of its errors.
const ERRORS: &str = "# Errors\n\n[`Error`] where the request was not sent, the service did not answer with a success, or a body was not JSON of its type.";

/// The files of the client of `calls`: `mod.rs` and `client.rs`, and
/// `types/mod.rs` where `untyped`, the contract naming no type.
pub(super) fn files(calls: &[Call<'_>], untyped: bool) -> Vec<Source> {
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
    client.line(OPENING);
    let encoded = calls
        .iter()
        .any(|call| call.queried() || !call.path.is_empty());
    let queried = calls.iter().any(Call::queried);
    if !calls.is_empty() {
        client.blank();
        client.open("impl<T: Transport> Client<T> {");
        for (index, call) in calls.iter().enumerate() {
            if index > 0 {
                client.blank();
            }
            operation(&mut client, call);
        }
        client.close("}");
    }
    if encoded {
        client.blank();
        client.line(ENCODED);
    }
    if queried {
        client.blank();
        client.line(QUERY);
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

/// A name of the contract as a Rust variable.
fn variable(name: &str) -> String {
    named(Language::Rust, name, Casing::Snake, Place::Variable)
}

/// Writes the function of `call`.
fn operation(writer: &mut Writer, call: &Call<'_>) {
    let operation = call.operation;
    let doc = operation
        .doc
        .as_deref()
        .map_or_else(|| ERRORS.to_owned(), |doc| format!("{doc}\n\n{ERRORS}"));
    writer.doc(&doc);
    let mut parameters: Vec<String> = call
        .path
        .iter()
        .chain(&call.required)
        .map(|name| format!("{}: &str", variable(name)))
        .collect();
    if let Some(body) = &operation.body {
        parameters.push(format!("body: &super::types::{body}"));
    }
    parameters.extend(
        call.optional
            .iter()
            .map(|name| format!("{}: Option<&str>", variable(name))),
    );
    let answer = operation.answer.as_ref().map_or_else(
        || "()".to_owned(),
        |answer| format!("super::types::{answer}"),
    );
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
    writer.line("let mut _target = String::new();");
    for piece in &call.pieces {
        let pushed = match piece {
            Piece::Text(text) => literal(Language::Rust, text),
            Piece::Parameter(name) => format!("&_encoded({})", variable(name)),
        };
        writer.line(&format!("_target.push_str({pushed});"));
    }
    if call.queried() {
        let pairs: Vec<String> = call
            .queries()
            .map(|name| {
                let value = variable(name);
                let value = if call.required.contains(&name) {
                    format!("Some({value})")
                } else {
                    value
                };
                format!("({}, {value})", literal(Language::Rust, name))
            })
            .collect();
        writer.line(&format!("_query(&mut _target, &[{}]);", pairs.join(", ")));
    }
    let body = if operation.body.is_some() {
        writer.line("let _body = ::serde_json::to_vec(body).map_err(Error::Json)?;");
        "Some(_body)"
    } else {
        "None"
    };
    writer.open("let _request = Request {");
    writer.line(&format!(
        "method: {},",
        literal(Language::Rust, operation.method.as_str())
    ));
    writer.line("target: _target,");
    writer.line(&format!("body: {body},"));
    writer.close("};");
    writer.line("let _answer = self.0.send(_request).await.map_err(Error::Transport)?;");
    writer.open("if !(200..300).contains(&_answer.status) {");
    writer.line("return Err(Error::Status(_answer));");
    writer.close("}");
    if operation.answer.is_some() {
        writer.line("::serde_json::from_slice(&_answer.body).map_err(Error::Json)");
    } else {
        writer.line("Ok(())");
    }
    writer.close("}");
}
