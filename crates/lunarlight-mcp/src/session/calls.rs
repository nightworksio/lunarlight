//! The requests that ask the application: what each must hold before it
//! is asked, and how what it answers is written.

use lunarlight_json::rpc::{self, Failure};
use lunarlight_json::{New, Object, Options, Value, parse_unique};

use super::lists::{Kept, result};
use super::{Ask, Held, Wanted};
use crate::content::{Content, Contents, Outcome, Prompted, ToolResult};
use crate::error::{Error, Reason};
use crate::limits::Limits;
use crate::method;
use crate::revision::Revision;
use crate::server::Server;
use crate::wire::squeezed;

/// The token a request asks its progress to be reported by: the
/// `progressToken` of its `_meta`, a string or an integer, where it has
/// one.
fn token_of(params: Object<'_>) -> Result<Option<Held>, Failure<'static>> {
    let Some(meta) = params.get("_meta") else {
        return Ok(None);
    };
    let Value::Object(meta) = meta.value() else {
        return Err(Failure::INVALID_PARAMS);
    };
    match meta.get("progressToken").map(|node| node.value()) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(Held::Text(text.to_owned()))),
        Some(Value::Number(number)) if whole(number) => Ok(Some(Held::Number(number.to_owned()))),
        Some(_) => Err(Failure::INVALID_PARAMS),
    }
}

/// Whether the number `written` is an integer as it is written: JSON
/// writes a `-` before a number or in its exponent alone, and an exponent
/// has an `e`.
pub(super) fn whole(written: &str) -> bool {
    written
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte == b'-')
}

/// The most places of a call's arguments that its failure names. One past
/// them is not named, and the failure says that there is more.
pub const MOST_PLACES: usize = 16;

/// What a call of a tool comes to before the application hears of it.
pub(super) enum Called {
    /// The arguments are off the tool's schema, which in `2025-11-25` is
    /// the tool's own failure: this result says so.
    Off(String),
    /// The tool of this name is called with these arguments, a JSON
    /// object that meets its schema, and its progress reported by this
    /// token.
    Asked(String, String, Option<Held>),
}

/// A call of a tool, read from the parameters of `tools/call`.
///
/// A call that names no tool the server has, or whose arguments are no
/// object, is invalid parameters in every revision. Arguments off the
/// tool's schema are invalid parameters before `2025-11-25`, and from it on
/// the tool's own failure, which a model reads and corrects itself by: the
/// result names each place that is off, by its JSON Pointer in the arguments
/// and the keyword it does not meet. A pointer is made of the client's own
/// keys and is answered to that client alone; no value is said.
pub(super) fn tool(
    server: &Server,
    revision: Revision,
    params: Option<Object<'_>>,
) -> Result<Called, Failure<'static>> {
    let params = params.ok_or(Failure::INVALID_PARAMS)?;
    let name = params.get("name").and_then(|node| node.as_str());
    let name = name.ok_or(Failure::INVALID_PARAMS)?;
    let found = server.tools().iter().find(|tool| tool.name == name);
    let tool = found.ok_or(Failure::INVALID_PARAMS)?;
    let arguments = match params.get("arguments") {
        None => "{}",
        Some(node) if matches!(node.value(), Value::Object(_)) => node.raw(),
        Some(_) => return Err(Failure::INVALID_PARAMS),
    };
    let token = token_of(params)?;
    let every = tool
        .input
        .check_every(arguments, MOST_PLACES)
        .map_err(|_| Failure::INVALID_PARAMS)?;
    if every.holds() {
        return Ok(Called::Asked(name.to_owned(), arguments.to_owned(), token));
    }
    if revision < Revision::November2025 {
        return Err(Failure::INVALID_PARAMS);
    }
    let places = every.places().iter();
    let places: Vec<String> = places
        .map(|place| format!("\"{}\" ({})", place.pointer(), place.failure().keyword()))
        .collect();
    let more = if every.is_cut() { " and elsewhere" } else { "" };
    let said = format!(
        "The arguments do not meet the tool's input schema at {}{more}.",
        places.join(", ")
    );
    let block = Content::text(&said);
    let content = New::Array(vec![block.value()]);
    let members = vec![("content", content), ("isError", New::Bool(true))];
    Ok(Called::Off(result(server, revision, Kept::Unsaid, members)))
}

/// What the application's `outcome` answers the question `wanted` with in
/// `revision`: a result, or the failure the request is refused with.
///
/// A resource that is not there has a code of its own in a session, and is
/// invalid parameters from `2026-07-28` on.
pub(super) fn resulted<'w>(
    server: &Server,
    revision: Revision,
    wanted: &'w Wanted,
    outcome: &Outcome,
) -> Result<Result<String, Failure<'w>>, Error> {
    match (wanted, outcome) {
        (_, Outcome::Failed) => Ok(Err(Failure::INTERNAL_ERROR)),
        (Wanted::Tool(name), Outcome::Tool(given)) => {
            tool_result(server, revision, name, given).map(Ok)
        }
        (Wanted::Resource(_), Outcome::Resource(contents)) => {
            Ok(Ok(read_result(server, revision, contents)))
        }
        (Wanted::Resource(uri), Outcome::NotFound) => {
            let code = if revision.stateless() {
                rpc::INVALID_PARAMS
            } else {
                method::RESOURCE_NOT_FOUND
            };
            let uri = New::Object(vec![("uri", New::String(uri))]);
            Ok(Err(Failure::new(code, "Resource not found").data(uri)))
        }
        (Wanted::Prompt, Outcome::Prompt(prompted)) => {
            prompt_result(server, revision, prompted).map(Ok)
        }
        _ => Err(Error::new(Reason::Mismatched)),
    }
}

/// What a tool gave, as the result of `tools/call` in `revision`.
///
/// What it gave as an object is read as JSON with each member once,
/// written on one line, and held to the output schema of the tool named
/// `name`, where the server still has it and it promises one: a tool that
/// did not fail gives an object that meets it. `2025-03-26` has no form for
/// the object, so there it is checked and not written.
fn tool_result(
    server: &Server,
    revision: Revision,
    name: &str,
    given: &ToolResult,
) -> Result<String, Error> {
    let content = blocks(revision, given.content.iter())?;
    let structured = match &given.structured {
        Some(text) => {
            let options = Options::new().limits(server.limits().json());
            let object = parse_unique(text, &options)
                .is_ok_and(|document| matches!(document.root().value(), Value::Object(_)));
            if !object {
                return Err(Error::new(Reason::Structured));
            }
            Some(squeezed(text))
        }
        None => None,
    };
    let tool = server.tools().iter().find(|tool| tool.name == name);
    let promised = tool.and_then(|tool| tool.output.as_ref());
    if let Some((_, schema)) = promised.filter(|_| !given.failed) {
        let text = structured
            .as_deref()
            .ok_or_else(|| Error::new(Reason::OffSchema))?;
        match schema.check(text) {
            Ok(None) => {}
            Ok(Some(off)) => return Err(Error::because(Reason::OffSchema, off.keyword())),
            Err(error) => return Err(Error::because(Reason::OffSchema, error.kind())),
        }
    }
    let mut members = vec![("content", New::Array(content))];
    if let Some(structured) = structured
        .as_deref()
        .filter(|_| revision >= Revision::June2025)
    {
        members.push(("structuredContent", New::Raw(structured)));
    }
    if given.failed {
        members.push(("isError", New::Bool(true)));
    }
    Ok(result(server, revision, Kept::Unsaid, members))
}

/// `content` as the protocol writes each block, where `revision` has a
/// form for every one of them.
fn blocks<'c>(
    revision: Revision,
    content: impl Iterator<Item = &'c Content>,
) -> Result<Vec<New<'c>>, Error> {
    content
        .map(|block| {
            if block.fits(revision) {
                Ok(block.value())
            } else {
                Err(Error::new(Reason::Unsupported))
            }
        })
        .collect()
}

/// A reading of a resource, from the parameters of `resources/read`: its
/// URI, which is not empty and within the limits, and the token its
/// progress is reported by.
pub(super) fn resource(
    limits: Limits,
    params: Option<Object<'_>>,
) -> Result<(String, Option<Held>), Failure<'static>> {
    let params = params.ok_or(Failure::INVALID_PARAMS)?;
    let uri = params
        .get("uri")
        .and_then(|node| node.as_str())
        .filter(|uri| !uri.is_empty() && uri.len() <= limits.most_uri())
        .ok_or(Failure::INVALID_PARAMS)?;
    Ok((uri.to_owned(), token_of(params)?))
}

/// What a resource holds, as the result of `resources/read` in `revision`.
fn read_result(server: &Server, revision: Revision, contents: &[Contents]) -> String {
    let parts = contents.iter().map(Contents::value).collect();
    let members = vec![("contents", New::Array(parts))];
    result(server, revision, Kept::Once, members)
}

/// A request for a prompt, from the parameters of `prompts/get`: the
/// question to the application, and the token its progress is reported by.
///
/// A name no prompt of the server has is invalid parameters, and so are an
/// argument that is no string, one the prompt does not take, and one it
/// requires that is missing. The arguments are handed on in the order the
/// prompt lists them.
pub(super) fn prompt(
    server: &Server,
    params: Option<Object<'_>>,
) -> Result<(Ask, Option<Held>), Failure<'static>> {
    let params = params.ok_or(Failure::INVALID_PARAMS)?;
    let name = params.get("name").and_then(|node| node.as_str());
    let name = name.ok_or(Failure::INVALID_PARAMS)?;
    let found = server.prompts().iter().find(|prompt| prompt.name == name);
    let prompt = found.ok_or(Failure::INVALID_PARAMS)?;
    let given = match params.get("arguments").map(|node| node.value()) {
        None => None,
        Some(Value::Object(given)) => Some(given),
        Some(_) => return Err(Failure::INVALID_PARAMS),
    };
    let taken = |key: &str| prompt.arguments.iter().any(|argument| argument.name == key);
    if given.is_some_and(|given| !given.members().all(|member| taken(member.name()))) {
        return Err(Failure::INVALID_PARAMS);
    }
    let mut arguments = Vec::new();
    for argument in &prompt.arguments {
        match given.and_then(|given| given.get(&argument.name)) {
            Some(node) => {
                let value = node.as_str().ok_or(Failure::INVALID_PARAMS)?;
                arguments.push((argument.name.clone(), value.to_owned()));
            }
            None if argument.required => return Err(Failure::INVALID_PARAMS),
            None => {}
        }
    }
    let ask = Ask::Prompt {
        name: name.to_owned(),
        arguments,
    };
    Ok((ask, token_of(params)?))
}

/// A prompt's messages, as the result of `prompts/get` in `revision`.
fn prompt_result(
    server: &Server,
    revision: Revision,
    prompted: &Prompted,
) -> Result<String, Error> {
    let content = blocks(
        revision,
        prompted.messages.iter().map(|(_, content)| content),
    )?;
    let messages = prompted
        .messages
        .iter()
        .zip(content)
        .map(|((assistant, _), content)| {
            let role = if *assistant { "assistant" } else { "user" };
            New::Object(vec![("role", New::String(role)), ("content", content)])
        })
        .collect();
    let mut members = Vec::new();
    if let Some(description) = &prompted.description {
        members.push(("description", New::String(description)));
    }
    members.push(("messages", New::Array(messages)));
    Ok(result(server, revision, Kept::Unsaid, members))
}
