//! A client in Rust: `mod.rs`, which declares the client and the types,
//! and `client.rs`, the operations over a transport of the caller's.
//!
//! The client's own locals and helpers are named with a `_` after them,
//! `target_` and `encoded_`: a parameter's name only ends in one where
//! Rust keeps the word, as `self_`, and none of these is a word Rust
//! keeps, so no parameter hides one, and none starts with `_`, which a
//! linter reads as a name left unused.

use lunarlight_codegen::{Casing, Language, Place, Writer, inert, span};
use lunarlight_http::Keyed;

use super::{Answered, Call, HEADER, Piece, Source, going, keyed, literal, named, what};
use crate::carrier::Carrier;
use crate::operation::{Held, Refusal};

mod fault;
mod finite;
mod runtime;

use fault::FAULT;
use finite::FINITE;
use runtime::{
    CLIENT, CREDENTIAL, CREDENTIAL_DEBUG, DOWNLOAD, ENCODED, ERRORS, ERRORS_OF_A_STREAM,
    ERRORS_OF_SEVERAL, EVENTS, GUARDED_CLIENT, HEADERS, JSON_SAID, JSON_VARIANT, OPENING, PROBLEM,
    QUERY, REASONS, REFUSED, REFUSED_SAID, REFUSED_VARIANT, REQUEST, REQUEST_CREDENTIAL,
    REQUEST_DEBUG, STREAMS,
};

/// The files of the client of `calls`: `mod.rs` and `client.rs`,
/// `finite.rs` where an operation sends a body, and `types/mod.rs` where
/// `untyped`, the contract naming no type; sent with a credential as
/// `carrier` says where the contract has one.
pub(super) fn files(
    calls: &[Call<'_>],
    untyped: bool,
    carrier: Option<&Carrier>,
    refused: &[&Refusal],
) -> Vec<Source> {
    let sent = calls.iter().any(|call| call.operation.body.is_some());
    let mut client = Writer::new(Language::Rust);
    client.comment(HEADER);
    client.blank();
    client.module_doc("The service's operations, over a transport of the caller's.");
    client.blank();
    let keys = keyed::any(calls);
    opening(&mut client, carrier, !refused.is_empty(), keys);
    let encoded = calls
        .iter()
        .any(|call| call.queried() || !call.path.is_empty());
    let queried = calls.iter().any(Call::queried);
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
            operation(&mut client, call, sent, keys);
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
    if calls.iter().any(Call::declines) {
        client.blank();
        client.line(PROBLEM);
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
    let mut files = vec![
        source("mod.rs", modules(sent)),
        source("client.rs", client.finish()),
    ];
    if sent {
        files.push(source("finite.rs", finite()));
    }
    if untyped {
        let mut types = Writer::new(Language::Rust);
        types.comment(HEADER);
        files.push(source("types/mod.rs", types.finish()));
    }
    files
}

/// The file at `path` of `text`.
fn source(path: &str, text: String) -> Source {
    Source {
        path: path.to_owned(),
        text,
    }
}

/// The text of `mod.rs`, of a client that sends a body where `sent`.
fn modules(sent: bool) -> String {
    let mut module = Writer::new(Language::Rust);
    module.comment(HEADER);
    module.blank();
    module.line("pub mod client;");
    if sent {
        module.line("mod finite;");
    }
    module.line("pub mod types;");
    module.finish()
}

/// The text of `finite.rs`.
fn finite() -> String {
    let mut finite = Writer::new(Language::Rust);
    finite.comment(HEADER);
    finite.blank();
    finite.module_doc("What a body is checked with before it is written.");
    finite.blank();
    finite.line(FINITE);
    finite.finish()
}

/// Writes what `client.rs` holds before its operations: the request, the
/// answer, the transport, the error, of a refusal where the contract
/// names one, and the client, the credential where the contract has one, and
/// the key where an operation is asked with one.
fn opening(writer: &mut Writer, carrier: Option<&Carrier>, refused: bool, keys: bool) {
    writer.line(REQUEST);
    if carrier.is_some() {
        writer.line(REQUEST_CREDENTIAL);
    }
    if keys {
        writer.line(keyed::RUST_FIELD);
    }
    writer.line("}");
    writer.blank();
    writer.line(REQUEST_DEBUG);
    if carrier.is_some() {
        writer.line("            .field(\"credential\", &self.credential)");
    }
    if keys {
        writer.line("            .field(\"idempotency_key\", &self.idempotency_key)");
    }
    writer.line("            .finish_non_exhaustive()\n    }\n}");
    writer.blank();
    if keys {
        writer.line(keyed::RUST);
        writer.blank();
    }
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
    writer.line(FAULT);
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
        writer.doc(&format!("{}.", span(&refusal.code)));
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

/// The name of the enum of what `call` answers with, where it answers on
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
        "What `{function}` answers with: a variant for each status it answers on."
    ));
    writer.line("#[derive(Debug, Clone, PartialEq)]");
    writer.open(&format!("pub enum {} {{", answers_name(call)));
    for answered in &call.answers {
        writer.doc(&format!("Answered on `{}`.", answered.status));
        let variant = variant(answered);
        let line = match answer_type(answered) {
            Some(answer) => format!("{variant}({answer}),"),
            None => format!("{variant},"),
        };
        writer.line(&line);
    }
    writer.close("}");
}

/// The type of the body `answered` answers with, where it answers with
/// one of a type: the type, or a `Vec` of it where it answers with a list.
fn answer_type(answered: &Answered<'_>) -> Option<String> {
    let (_, answer) = answered.answer.as_ref()?;
    Some(if answered.listed {
        format!("Vec<super::types::{answer}>")
    } else {
        format!("super::types::{answer}")
    })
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
/// where `credential` is how its request takes it, and whose requests say
/// the key they are named by where `keys`.
fn operation(writer: &mut Writer, call: &Call<'_>, credential: Option<&str>, keys: bool) {
    let operation = call.operation;
    let single = call.single();
    let errors = if call.events().is_some() || call.file().is_some() {
        ERRORS_OF_A_STREAM
    } else if single.is_some() {
        ERRORS
    } else {
        ERRORS_OF_SEVERAL
    };
    let doc = what(operation).map_or_else(|| errors.to_owned(), |doc| format!("{doc}\n\n{errors}"));
    writer.doc(&doc);
    // Rustdoc reads a note as Markdown.
    if let Some(said) = going(operation, inert) {
        let said = literal(Language::Rust, &said);
        writer.line(&format!("#[deprecated(note = {said})]"));
    }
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
        parameters.push(if call.body_listed {
            format!("body: &[super::types::{body}]")
        } else {
            format!("body: &super::types::{body}")
        });
    }
    let key = variable(keyed::NAME);
    if operation.keyed == Some(Keyed::Required) {
        parameters.push(format!("{key}: &IdempotencyKey"));
    }
    parameters.extend(call.optional.iter().map(|name| typed(name, "Option<&str>")));
    if operation.keyed == Some(Keyed::Optional) {
        parameters.push(format!("{key}: Option<&IdempotencyKey>"));
    }
    let answer = match (call.events(), single) {
        (Some((_, event)), _) => format!("Events<T::Stream, super::types::{event}>"),
        _ if call.file() == Some(Held::Stream) => "Opened<T::Stream>".to_owned(),
        _ if call.file() == Some(Held::Memory) => "Download".to_owned(),
        (None, Some(single)) => answer_type(single).unwrap_or_else(|| "()".to_owned()),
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
    request(writer, call, credential, keys);
    let transport = if credential.is_some() {
        "transport"
    } else {
        "0"
    };
    received(writer, call, transport);
    writer.close("}");
}

/// Writes the request of `call` as `request_`, its credential and its key as
/// [`operation`] is told of them.
fn request(writer: &mut Writer, call: &Call<'_>, credential: Option<&str>, keys: bool) {
    let operation = call.operation;
    let body = if operation.body.is_some() {
        writer.line("::serde::Serialize::serialize(body, super::finite::FiniteBody)?;");
        writer.line("let body_ = ::serde_json::to_vec(body)?;");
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
        "route: {},",
        literal(Language::Rust, operation.template())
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
    if keys {
        let key = variable(keyed::NAME);
        let sent = match operation.keyed {
            Some(Keyed::Required) => format!("Some({key}.clone())"),
            Some(Keyed::Optional) => format!("{key}.cloned()"),
            None => "None".to_owned(),
        };
        writer.line(&format!("{key}: {sent},"));
    }
    writer.close("};");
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
            writer.line("::serde_json::from_slice(&answer_.body).map_err(Error::from)");
        } else {
            writer.line("Ok(())");
        }
        return;
    }
    let answers = answers_name(call);
    writer.open("match answer_.status {");
    if call.declines() {
        writer.line(&format!("_ if problem_(&answer_) => Err({failed}),"));
    }
    for answered in &call.answers {
        let variant = format!("{answers}::{}", variant(answered));
        let read = if answered.answer.is_some() {
            format!("::serde_json::from_slice(&answer_.body).map({variant}).map_err(Error::from)")
        } else {
            format!("Ok({variant})")
        };
        writer.line(&format!("{} => {read},", answered.status));
    }
    writer.line(&format!("_ => Err({failed}),"));
    writer.close("}");
}
