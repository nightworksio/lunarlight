//! One operation of a document of any writer, read as the operation of a
//! contract it is, with each part of it a contract does not hold listed.

use std::collections::BTreeSet;

use lunarlight_codegen::Casing;
use lunarlight_http::PathTemplate;
use lunarlight_json::{Node, Value};
use lunarlight_moth::Keyed;

use super::latest::local;
use super::schema::COMPONENTS;
use super::skipped::Reason;
use super::{Found, Guard, Reader, token};
use crate::carrier::Carrier;
use crate::error::{Error, Kind};
use crate::keyed::{self, HEADER};
use crate::media::{EVENTS, FILE, JSON, PROBLEM, STREAMED, is_json};
use crate::openapi::{UNPROCESSABLE, ruled_by, unread};
use crate::operation::{Carried, Form, Held, Operation, Query, Success};
use crate::retirement::{self, DEPRECATED, RETIREMENT};
use crate::rule::named;
use crate::valid::{ERRORS, ERRORS_CUT, POINTER, REASON};

/// What a schema says of a file and no more, beside that it is a string:
/// how its bytes are written.
const BYTES: [&str; 3] = ["format", "contentMediaType", "contentEncoding"];

/// The media type `written` names, without its parameters, in lower
/// case: `Application/JSON; charset=utf-8` is `application/json`.
fn essence(written: &str) -> String {
    let named = written.split(';').next().unwrap_or(written);
    named.trim().to_ascii_lowercase()
}

/// The media type of `content` that is `media`, where it has one.
fn of<'d>(content: Node<'d>, media: &str) -> Option<Node<'d>> {
    content
        .children()
        .find(|written| essence(written.name()) == media)
}

/// Whether `schema` says a text and nothing more.
fn text(schema: Node<'_>) -> bool {
    let mut members = schema.children();
    let only = members.next().filter(|_| members.next().is_none());
    only.is_some_and(|only| only.name() == "type" && only.as_str() == Some("string"))
}

/// Whether `node`'s member `key` is `true`.
fn yes(node: Node<'_>, key: &str) -> bool {
    matches!(
        node.get(key.into()).map(|it| it.value()),
        Some(Value::Bool(true))
    )
}

/// How the credential of the scheme of security `scheme` is sent: a key
/// of `apiKey` in a header a credential can be sent in, or a bearer token,
/// which `http` and `bearer`, `oauth2` and `openIdConnect` each are.
fn carrier(scheme: Node<'_>) -> Option<Carrier> {
    let field = |key: &str| scheme.get(key.into()).and_then(|node| node.as_str());
    match (field("type"), field("in"), field("name"), field("scheme")) {
        (Some("apiKey"), Some("header"), Some(header), _) => {
            Some(Carrier::header(header)).filter(Carrier::sendable)
        }
        (Some("http"), _, _, Some(bearer)) if bearer.eq_ignore_ascii_case("bearer") => {
            Some(Carrier::bearer())
        }
        (Some("oauth2" | "openIdConnect"), _, _, _) => Some(Carrier::bearer()),
        _ => None,
    }
}

/// The one scheme `requirement` names, where it names one and no more.
fn one(requirement: Node<'_>) -> Option<Node<'_>> {
    let mut schemes = requirement.children();
    schemes.next().filter(|_| schemes.next().is_none())
}

impl<'d> Reader<'d> {
    /// The credential the document `root` is guarded by: the first
    /// requirement of its `security` that is of one scheme a credential is
    /// sent as, or, where the document has no `security`, the first such
    /// of an operation. Each scheme and each requirement of the document
    /// that is not it is listed.
    pub(super) fn guard(&mut self, root: Node<'d>, found: &[Found<'d>]) -> Option<Guard<'d>> {
        let rooted = root.get("security".into());
        let required: Vec<Node<'d>> = match rooted {
            Some(security) => vec![security],
            None => found
                .iter()
                .filter_map(|found| found.item.get("security".into()))
                .collect(),
        };
        let schemes = self.schemes.clone();
        let guard = required
            .iter()
            .flat_map(Node::children)
            .filter_map(one)
            .find_map(|named| {
                let scheme = schemes.get(named.name())?;
                Some((named.name(), *scheme, carrier(*scheme)?))
            });
        if let Some(security) = rooted {
            let held = guard.as_ref().map(|(scheme, _, _)| *scheme);
            self.required(security, held);
        }
        for (name, scheme) in &schemes {
            match &guard {
                Some((held, _, _)) if held == name => {
                    let known = ["type", "in", "name", "scheme"];
                    self.skips.rest(*scheme, &known);
                }
                _ => self.skips.push(Reason::Security, *scheme),
            }
        }
        guard.map(|(scheme, _, carrier)| Guard {
            scheme,
            carrier,
            rooted: rooted.is_some(),
        })
    }

    /// Whether `security` requires the scheme `held` alone, in one of the
    /// requirements it may be met by; each other requirement is listed,
    /// and the scopes it asks of the scheme.
    fn required(&mut self, security: Node<'d>, held: Option<&str>) -> bool {
        let mut guarded = false;
        for requirement in security.children() {
            match one(requirement).filter(|named| Some(named.name()) == held) {
                Some(named) if !guarded => {
                    guarded = true;
                    if named.children().next().is_some() {
                        self.skips.push(Reason::Security, named);
                    }
                }
                _ => self.skips.push(Reason::Security, requirement),
            }
        }
        guarded
    }

    /// The operation `found` writes, named `name`, in a document guarded
    /// by `scheme`, required of each operation where its flag says so, and
    /// the name of each type it wrote in place, which is a type of the
    /// contract while the contract holds the operation.
    ///
    /// # Errors
    ///
    /// [`Error`] where the operation is not one a contract holds: of the
    /// kind [`Kind::Template`] where its path is no template,
    /// [`Kind::Unread`] at the part that is not read, and
    /// [`Kind::Conflict`] where a type written in place is named as another
    /// type is.
    pub(super) fn operation(
        &mut self,
        found: &Found<'d>,
        name: &str,
        scheme: Option<(&str, bool)>,
    ) -> Result<(Operation, Vec<String>), Error> {
        let read = self.read(found, name, scheme);
        // A type written in place of an operation left out is no type of
        // the contract.
        let written = std::mem::take(&mut self.pending);
        let operation = read?;
        let placed = written
            .iter()
            .map(|candidate| candidate.name.clone())
            .collect();
        for candidate in written {
            self.keep(candidate);
        }
        Ok((operation, placed))
    }

    /// The operation `found` writes, as [`operation`](Self::operation)
    /// reads it, each type written in place kept.
    fn read(
        &mut self,
        found: &Found<'d>,
        name: &str,
        scheme: Option<(&str, bool)>,
    ) -> Result<Operation, Error> {
        let item = found.item;
        // `deprecated` alone names no day a client is told of, so it is
        // held only beside a retirement that does.
        let retirement = item.get(RETIREMENT.into()).and_then(retirement::read);
        let mut known = vec![
            "operationId",
            "description",
            "parameters",
            "requestBody",
            "responses",
            "security",
        ];
        if retirement.is_some() {
            known.extend([DEPRECATED, RETIREMENT]);
        }
        self.skips.rest(item, &known);
        if found.path.is_none() {
            return Err(Error::new(Kind::Template, found.template));
        }
        let mut operation = Operation::new(found.method, name, found.template);
        operation.doc = item
            .get("description".into())
            .and_then(|node| node.as_str())
            .map(str::to_owned);
        operation.retirement = retirement;
        // Another writer's header of this name is not said to be refused as
        // Moth refuses one, so it is listed as any other header is.
        let refused = item.get("responses".into()).is_some_and(|responses| {
            let mut responses = responses.children();
            responses.any(|response| keyed::refuses(members(response)))
        });
        (operation.query, operation.keyed) = self.parameters(found, refused);
        if let Some(body) = item.get("requestBody".into()) {
            let (named, listed) = self.body(body, name)?;
            operation.body = Some(named);
            operation.body_carried = Carried::of(listed);
        }
        let responses = item.get("responses".into()).ok_or_else(|| unread(item))?;
        operation = self.responses(operation, responses)?;
        let held = scheme.map(|(held, _)| held);
        operation.public = match item.get("security".into()) {
            Some(security) => !self.required(security, held),
            None => scheme.is_some_and(|(_, rooted)| !rooted),
        };
        Ok(operation)
    }

    /// The parameters of the query of `found`: those of its path item
    /// that it does not write itself, then its own. A parameter of the
    /// path is its template's already, and the header of an
    /// `Idempotency-Key` says whether each request names one, where the
    /// operation is `refused` for its key as Moth refuses one; any other is
    /// listed.
    fn parameters(&mut self, found: &Found<'d>, refused: bool) -> (Vec<Query>, Option<Keyed>) {
        let own: Vec<Node<'d>> = found
            .item
            .get("parameters".into())
            .into_iter()
            .flat_map(|parameters| parameters.children())
            .filter_map(|node| self.parameter(node))
            .collect();
        let placed = |node: &Node<'d>| {
            let field = |key: &str| node.get(key.into()).and_then(|it| it.as_str());
            (field("in"), field("name"))
        };
        let written: BTreeSet<_> = own.iter().map(placed).collect();
        let shared: Vec<Node<'d>> = found
            .shared
            .into_iter()
            .flat_map(|parameters| parameters.children())
            .filter_map(|node| self.parameter(node))
            .filter(|shared| !written.contains(&placed(shared)))
            .collect();
        let (mut query, mut keyed) = (Vec::new(), None);
        for parameter in shared.into_iter().chain(own) {
            let field = |key: &str| parameter.get(key.into()).and_then(|it| it.as_str());
            let known = [
                "name", "in", "required", "schema", "content", "style", "explode",
            ];
            let routed = |name: &str| {
                let mut named = found.path.iter().flat_map(PathTemplate::parameters);
                named.any(|held| held == name)
            };
            match (field("in"), field("name")) {
                (Some("path"), Some(name)) if routed(name) => {
                    self.skips.rest(parameter, &known);
                    // A parameter of the path is one text, however its
                    // schema is written.
                    let _listed = self.texts(parameter);
                }
                (Some("query"), Some(name)) => {
                    self.skips.rest(parameter, &known);
                    query.push(Query {
                        name: name.to_owned(),
                        required: yes(parameter, "required"),
                        repeated: self.texts(parameter),
                    });
                }
                (Some("header"), Some(name))
                    if refused && keyed.is_none() && name.eq_ignore_ascii_case(HEADER) =>
                {
                    self.skips.rest(parameter, &known);
                    let _listed = self.texts(parameter);
                    keyed = Some(keyed::asked(yes(parameter, "required")));
                }
                _ => self.skips.push(Reason::Parameter, parameter),
            }
        }
        (query, keyed)
    }

    /// The parameter `written` is, or names by a `$ref`.
    fn parameter(&mut self, written: Node<'d>) -> Option<Node<'d>> {
        Self::resolved(
            &mut self.skips,
            self.latest,
            &self.parameters,
            "parameters",
            written,
        )
    }

    /// Whether `parameter` is texts repeated, each a pair of its own: a
    /// list written in the `form` style and exploded, as a query writes
    /// one by default. Where its schema says more than a text, or than
    /// texts so repeated, it is listed, and the parameter is a text.
    fn texts(&mut self, parameter: Node<'d>) -> bool {
        let Some(schema) = parameter.get("schema".into()) else {
            self.skips.push(Reason::ParameterSchema, parameter);
            return false;
        };
        if text(schema) {
            return false;
        }
        let field = |key: &str| parameter.get(key.into()).map(|node| node.value());
        let formed = matches!(field("style"), None | Some(Value::String("form")));
        let exploded = matches!(field("explode"), None | Some(Value::Bool(true)));
        let listed = schema.get("type".into()).and_then(|it| it.as_str()) == Some("array");
        let repeated = listed && formed && exploded;
        let plain = repeated
            && schema.children().count() == 2
            && schema.get("items".into()).is_some_and(text);
        if !plain {
            self.skips.push(Reason::ParameterSchema, schema);
        }
        repeated
    }

    /// The name of the type of the body `written`, of JSON, of the
    /// operation `name`, and whether the body is a list of it. A body a
    /// request may leave out is listed, and each other media type.
    fn body(&mut self, written: Node<'d>, name: &str) -> Result<(String, bool), Error> {
        let body = Self::resolved(
            &mut self.skips,
            self.latest,
            &self.bodies,
            "requestBodies",
            written,
        )
        .ok_or_else(|| unread(written))?;
        self.skips.rest(body, &["required", "content"]);
        let content = body.get("content".into()).ok_or_else(|| unread(body))?;
        let json = self.json(content).ok_or_else(|| unread(content))?;
        if !yes(body, "required") {
            self.skips.push(Reason::OptionalBody, body);
        }
        self.carried(json, &format!("{name} body"))
    }

    /// The media type of `content` that is read as JSON, with each other
    /// one listed: `application/json` where it has it, and else the first
    /// of the structured suffix `+json`, as `application/vnd.api+json`,
    /// which is JSON too. A contract holds no media type of its own, so
    /// one of the suffix is listed as what a client sends and asks for as
    /// `application/json`.
    pub(super) fn json(&mut self, content: Node<'d>) -> Option<Node<'d>> {
        let suffixed = || {
            let mut written = content.children();
            written.find(|written| is_json(&essence(written.name())))
        };
        let json = of(content, JSON).or_else(suffixed)?;
        if essence(json.name()) != JSON {
            self.skips.push(Reason::SentAsJson, json);
        }
        self.others(content, json);
        Some(json)
    }

    /// Lists each media type of `content` but `read`.
    fn others(&mut self, content: Node<'d>, read: Node<'d>) {
        for other in content.children().filter(|other| *other != read) {
            self.skips.push(Reason::MediaType, other);
        }
    }

    /// The name of the type the media type `media` carries, and whether
    /// it carries a list of it: the type its schema is, or the type of
    /// each item where its schema is a list, written in place or as the
    /// component it names. A type written in place is named after `base`.
    fn carried(&mut self, media: Node<'d>, base: &str) -> Result<(String, bool), Error> {
        let media = self.media(media)?;
        self.skips.rest(media, &["schema"]);
        let schema = media.get("schema".into()).ok_or_else(|| unread(media))?;
        self.said(schema, base)
    }

    /// The name of the type the schema `schema` of a body, an answer or an
    /// event is, and whether it is a list of it, as
    /// [`carried`](Self::carried) says.
    fn said(&mut self, schema: Node<'d>, base: &str) -> Result<(String, bool), Error> {
        let named = self.named(schema);
        let each = match &named {
            // A component that is a list is the list its user carries.
            Some(name) => {
                let list = self.schemas.get(name.as_str()).copied().and_then(items);
                // An item written in place is a type of each that names it.
                list.filter(|each| self.skips.reaches(*each))
            }
            None => items(schema),
        };
        let Some(each) = each else {
            return Ok((self.typed(named, schema, base)?, false));
        };
        if named.is_none() {
            // A contract holds a list of a type, and no more of what a
            // schema says of the list.
            self.skips.rest(schema, &["type", "items"]);
        }
        let item = self.named(each);
        Ok((self.typed(item, each, base)?, true))
    }

    /// The component the schema `schema` names, where it is a reference
    /// to one and no more. What stands beside the reference is listed, as
    /// it says nothing in 3.0.
    pub(super) fn named(&mut self, schema: Node<'d>) -> Option<String> {
        let reference = schema.get("$ref".into());
        let alone = self.old || schema.children().count() == 1;
        let component = reference
            .filter(|_| alone)
            .and_then(|reference| reference.as_str())
            .and_then(|to| local(self.latest, to).strip_prefix(COMPONENTS))
            .filter(|name| !name.is_empty() && !name.contains('/'))?;
        for beside in schema.children().filter(|member| member.name() != "$ref") {
            self.skips.push(Reason::Keyword, beside);
        }
        Some(token(component))
    }

    /// The name of the type `schema` is: `named`, the component it names,
    /// or one after `base` where it is written in place, which is a type
    /// of the contract once the operation is read whole.
    fn typed(
        &mut self,
        named: Option<String>,
        schema: Node<'d>,
        base: &str,
    ) -> Result<String, Error> {
        if let Some(named) = named {
            return Ok(named);
        }
        let name = Casing::Pascal.of(base);
        let candidate = self.candidate(&name, schema);
        match self
            .types
            .get(&name)
            .and_then(|at| self.candidates.get(*at))
        {
            Some(held) if held.schema == candidate.schema => {}
            Some(_) => return Err(Error::new(Kind::Conflict, &name)),
            None => self.pending.push(candidate),
        }
        Ok(name)
    }

    /// `operation`, answering as `responses` say: each status of success
    /// with its answer, each status of an error with the problems it
    /// names, and `422` with each place its body is off, which says the
    /// body is checked. Any other response is listed.
    fn responses(
        &mut self,
        mut operation: Operation,
        responses: Node<'d>,
    ) -> Result<Operation, Error> {
        let mut successes = Vec::new();
        for written in responses.children() {
            let status = written.name().parse::<u16>().ok();
            let Some(response) = Self::resolved(
                &mut self.skips,
                self.latest,
                &self.responses,
                "responses",
                written,
            ) else {
                continue;
            };
            match status {
                Some(status) if (200..=299).contains(&status) => {
                    successes.push((status, response));
                }
                Some(status) if (400..=599).contains(&status) => {
                    // The places a body is off are read as this crate
                    // writes them, on their status alone, beside any
                    // problem the status names by its code.
                    let checked = status == UNPROCESSABLE && places(response);
                    if checked {
                        operation.checked = true;
                        operation.rules = self.rules(response);
                    }
                    match codes(response) {
                        Some(named) => {
                            for code in named {
                                operation = operation.refuses(code, status);
                            }
                        }
                        None if checked => {}
                        None if operation.keyed.is_some() && keyed::refuses(members(response)) => {}
                        None => {
                            self.skips.push(Reason::Response, written);
                            continue;
                        }
                    }
                    let content = response.get("content".into());
                    if let Some(content) = content
                        && let Some(problem) = of(content, PROBLEM)
                    {
                        self.others(content, problem);
                    }
                }
                None if written.name() == "default" && problem(response) => {}
                _ => self.skips.push(Reason::Response, written),
            }
        }
        if successes.is_empty() {
            return Err(unread(responses));
        }
        let several = successes.len() > 1;
        for (status, response) in successes {
            self.skips.rest(response, &["description", "content"]);
            let base = if several {
                format!("{} answer {status}", operation.name)
            } else {
                format!("{} answer", operation.name)
            };
            let success = self.answer(status, response, &base)?;
            // A stream and a file are each their operation's one success.
            if several && success.form != Form::Json {
                return Err(unread(response));
            }
            operation = operation.succeeding(success);
        }
        Ok(operation)
    }

    /// The kind of each rule `response`, which names each place a body is
    /// off, says a place may be named for. One that is no kind of a rule is
    /// listed: a client reads it as any other reason.
    fn rules(&mut self, response: Node<'d>) -> Vec<String> {
        let mut kinds = Vec::new();
        for written in members(response).map(ruled_by).unwrap_or_default() {
            match written.as_str().filter(|kind| named(kind)) {
                Some(kind) => kinds.push(kind.to_owned()),
                None => self.skips.push(Reason::Unheld, written),
            }
        }
        kinds
    }

    /// What `response` answers with on `status`, and in which form: JSON
    /// of a type or of a list of it where it has any, else a stream of
    /// events of a type, else a file, or nothing where it has no content.
    /// JSON is `application/json` or a media type of the suffix `+json`.
    /// A file is of the content type its media type names: the bytes of
    /// anything where the content has them, and the first it has where it
    /// does not. Each other media type is listed, and a stream whose
    /// events are each a list is not read.
    fn answer(&mut self, status: u16, response: Node<'d>, base: &str) -> Result<Success, Error> {
        let content = response.get("content".into());
        let first = content.and_then(|content| Some((content, content.children().next()?)));
        let Some((content, first)) = first else {
            return Ok(Success::new(status, None, Form::Json));
        };
        if let Some(json) = self.json(content) {
            let (answer, listed) = self.carried(json, base)?;
            return Ok(Success {
                listed,
                ..Success::new(status, Some(answer), Form::Json)
            });
        }
        if let Some(events) = of(content, EVENTS) {
            self.others(content, events);
            let media = self.media(events)?;
            let schema = self.events(media)?;
            let (answer, listed) = self.said(schema, base)?;
            // Each event's data is one value of its type.
            if listed {
                return Err(unread(events));
            }
            return Ok(Success::new(status, Some(answer), Form::Events));
        }
        let written = of(content, FILE).unwrap_or(first);
        self.others(content, written);
        let file = self.media(written)?;
        self.skips.rest(file, &["schema", STREAMED]);
        let bytes = |schema: Node<'d>| {
            schema.children().all(|said| match said.name() {
                "type" => said.as_str() == Some("string"),
                other => BYTES.contains(&other),
            })
        };
        if let Some(schema) = file.get("schema".into()).filter(|schema| !bytes(*schema)) {
            self.skips.push(Reason::Unheld, schema);
        }
        let held = if yes(file, STREAMED) {
            Held::Stream
        } else {
            Held::Memory
        };
        Ok(Success::file(status, held, &essence(written.name())))
    }
}

/// The schema of each item of the list `schema` says, where it says one:
/// `type` of `array`, and `items`.
fn items(schema: Node<'_>) -> Option<Node<'_>> {
    let array = schema.get("type".into()).and_then(|kind| kind.as_str()) == Some("array");
    schema.get("items".into()).filter(|_| array)
}

/// The members of the problem `response` answers with, where it is one.
fn members(response: Node<'_>) -> Option<Node<'_>> {
    response
        .get("content".into())
        .and_then(|content| of(content, PROBLEM))
        .and_then(|problem| problem.get("schema".into()))
        .and_then(|schema| schema.get("properties".into()))
}

/// Whether `response` names each place a body is off its type as this
/// crate writes them: a problem whose `errors` are each of a `pointer` and
/// a `reason`, beside `errors_cut`. Another writer's `errors` are of its
/// own making, which no client reads as these.
fn places(response: Node<'_>) -> bool {
    let members = members(response);
    let place = members
        .and_then(|members| members.get(ERRORS.into()))
        .and_then(|errors| errors.get("items".into()))
        .and_then(|place| place.get("properties".into()));
    members.is_some_and(|members| members.get(ERRORS_CUT.into()).is_some())
        && place.is_some_and(|place| {
            place.get(POINTER.into()).is_some() && place.get(REASON.into()).is_some()
        })
}

/// The code of each problem `response` answers with, as the member `code`
/// of its schema names them; nothing where it names none so.
fn codes(response: Node<'_>) -> Option<Vec<&str>> {
    let named = members(response)
        .and_then(|members| members.get("code".into()))
        .and_then(|code| code.get("enum".into()))?;
    let codes: Vec<&str> = named.children().filter_map(|code| code.as_str()).collect();
    (!codes.is_empty() && codes.len() == named.children().count()).then_some(codes)
}

/// Whether `response` is a problem and nothing else: content of
/// `application/problem+json` alone.
fn problem(response: Node<'_>) -> bool {
    response
        .get("content".into())
        .is_some_and(|content| content.children().count() == 1 && of(content, PROBLEM).is_some())
}
