//! What a server says of itself: the greeting that answers `initialize`,
//! what it is discovered as, and its lists, a page at a time; and how a
//! result is written.

use lunarlight_json::rpc::Failure;
use lunarlight_json::{New, Object};

use crate::method;
use crate::revision::Revision;
use crate::server::{Argument, Hints, Offered, Prompt, Resource, Server};
use crate::wire::{MOST_COUNTED, counted};

/// Whether the server has tools to speak of: it has one, or says its lists
/// change, so one may come.
pub(super) fn offers_tools(server: &Server) -> bool {
    server.changes() || !server.tools().is_empty()
}

/// Whether the server has resources to speak of, or templates of them.
pub(super) fn offers_resources(server: &Server) -> bool {
    server.changes() || !server.resources().is_empty() || !server.templates().is_empty()
}

/// Whether the server has prompts to speak of.
pub(super) fn offers_prompts(server: &Server) -> bool {
    server.changes() || !server.prompts().is_empty()
}

/// How long a client may keep a result, which it is told from
/// `2026-07-28` on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kept {
    /// Nothing is said of it: it answers one call, and no other.
    Unsaid,
    /// It is the client's own, and stale at once: what a resource holds,
    /// which the application alone knows the life of.
    Once,
    /// As the server says of its lists.
    Listed,
}

/// The result `members`, as `revision` writes one. From `2026-07-28` on it
/// says that it is whole, who the server is, and how long it may be `kept`.
pub(super) fn result(
    server: &Server,
    revision: Revision,
    kept: Kept,
    members: Vec<(&str, New<'_>)>,
) -> String {
    let fresh = match kept {
        Kept::Listed => server.fresh(),
        Kept::Once | Kept::Unsaid => 0,
    };
    let fresh = fresh.to_string();
    let mut members: Vec<(&str, New<'_>)> = members;
    if revision.stateless() {
        members.insert(0, ("resultType", New::String("complete")));
        if kept != Kept::Unsaid {
            let shared = kept == Kept::Listed && server.is_shared();
            let scope = if shared { "public" } else { "private" };
            members.push(("ttlMs", New::Number(&fresh)));
            members.push(("cacheScope", New::String(scope)));
        }
        let who = New::Object(vec![(method::SERVER_INFO, who(server, revision))]);
        members.push(("_meta", who));
    }
    New::Object(members).compact()
}

/// Who `server` is, as `revision` writes it.
fn who(server: &Server, revision: Revision) -> New<'_> {
    let info = server.info();
    let mut who = vec![("name", New::String(info.name()))];
    who.extend(titled(revision, info.shown()));
    who.push(("version", New::String(info.version())));
    New::Object(who)
}

/// A capability for each kind `server` has to speak of, each saying that
/// its list changes where `changes`.
fn capabilities(server: &Server, changes: bool) -> New<'static> {
    let capability = || {
        if changes {
            New::Object(vec![("listChanged", New::Bool(true))])
        } else {
            New::Object(Vec::new())
        }
    };
    let mut capabilities = Vec::new();
    if offers_prompts(server) {
        capabilities.push(("prompts", capability()));
    }
    if offers_resources(server) {
        capabilities.push(("resources", capability()));
    }
    if offers_tools(server) {
        capabilities.push(("tools", capability()));
    }
    New::Object(capabilities)
}

/// The answer to `initialize` in `revision`: the revision, what the server
/// can do, who it is, and what it tells a client of its use. A title has a
/// form from `2025-06-18` on.
pub(super) fn greeting(server: &Server, revision: Revision) -> String {
    let mut members = vec![
        ("protocolVersion", New::String(revision.name())),
        ("capabilities", capabilities(server, server.changes())),
        ("serverInfo", who(server, revision)),
    ];
    if let Some(told) = server.told() {
        members.push(("instructions", New::String(told)));
    }
    New::Object(members).compact()
}

/// The answer to `server/discover` in `revision`: every revision spoken,
/// the newest first, what the server can do, and what it tells a client of
/// its use.
///
/// No list is said to change: a client is told of a change on a stream of
/// `subscriptions/listen`, which this server does not open, and goes by how
/// long it may keep a list.
pub(super) fn discovered(server: &Server, revision: Revision) -> String {
    let mut members = vec![
        ("supportedVersions", spoken()),
        ("capabilities", capabilities(server, false)),
    ];
    members.extend(
        server
            .told()
            .map(|told| ("instructions", New::String(told))),
    );
    result(server, revision, Kept::Listed, members)
}

/// Every revision spoken, the newest first.
pub(super) fn spoken() -> New<'static> {
    let names = Revision::ALL.iter().rev();
    New::Array(names.map(|revision| New::String(revision.name())).collect())
}

/// The `title` member of `title`, where there is one and `revision` has a
/// form for it.
fn titled(revision: Revision, title: Option<&str>) -> Option<(&'static str, New<'_>)> {
    title
        .filter(|_| revision >= Revision::June2025)
        .map(|title| ("title", New::String(title)))
}

/// The member `key` of `text`, where there is one.
fn said<'t>(key: &'static str, text: Option<&'t String>) -> Option<(&'static str, New<'t>)> {
    text.map(|text| (key, New::String(text)))
}

/// The page of `entries` a request with `params` asks for: the entries of
/// it, and the cursor of the next where there is one.
///
/// A cursor is the place of the page's first entry, in decimal, and a
/// client hands back one it was given: one that is no such number, or that
/// names no entry after the first, is invalid parameters.
fn page<'e, T>(
    entries: &'e [T],
    most: usize,
    params: Option<Object<'_>>,
) -> Result<(&'e [T], Option<String>), Failure<'static>> {
    let start = match params.and_then(|params| params.get("cursor")) {
        None => 0,
        Some(node) => node
            .as_str()
            .and_then(|cursor| counted(cursor, MOST_COUNTED))
            .and_then(|at| usize::try_from(at).ok())
            .filter(|at| (1..entries.len()).contains(at))
            .ok_or(Failure::INVALID_PARAMS)?,
    };
    let end = start.saturating_add(most).min(entries.len());
    let next = (end < entries.len()).then(|| end.to_string());
    Ok((entries.get(start..end).unwrap_or_default(), next))
}

/// The list `key` of `items` as `revision` writes it, with the cursor of the
/// next page where there is one.
fn listed(
    server: &Server,
    revision: Revision,
    key: &'static str,
    items: Vec<New<'_>>,
    next: Option<&str>,
) -> String {
    let mut members = vec![(key, New::Array(items))];
    members.extend(next.map(|next| ("nextCursor", New::String(next))));
    result(server, revision, Kept::Listed, members)
}

/// A page of the tools, as the result of `tools/list` in `revision`. A
/// title and an output schema have a form from `2025-06-18` on.
pub(super) fn tools(
    server: &Server,
    revision: Revision,
    params: Option<Object<'_>>,
) -> Result<String, Failure<'static>> {
    let (entries, next) = page(server.tools(), server.limits().most_page(), params)?;
    let items = entries.iter().map(|tool| tool_of(revision, tool)).collect();
    Ok(listed(server, revision, "tools", items, next.as_deref()))
}

/// One tool, as a list names it.
fn tool_of(revision: Revision, tool: &Offered) -> New<'_> {
    let mut members = vec![("name", New::String(&tool.name))];
    members.extend(titled(revision, tool.title.as_deref()));
    members.extend(said("description", tool.description.as_ref()));
    members.push(("inputSchema", New::Raw(&tool.input_text)));
    if let Some((output, _)) = tool
        .output
        .as_ref()
        .filter(|_| revision >= Revision::June2025)
    {
        members.push(("outputSchema", New::Raw(output)));
    }
    let hints = hinted(tool.hints);
    if !hints.is_empty() {
        members.push(("annotations", New::Object(hints)));
    }
    New::Object(members)
}

/// The annotations of a tool, each that is said and no other: a client
/// reads what is left out as the protocol has it.
fn hinted(hints: Hints) -> Vec<(&'static str, New<'static>)> {
    [
        ("readOnlyHint", hints.read_only),
        ("destructiveHint", hints.destructive),
        ("idempotentHint", hints.idempotent),
        ("openWorldHint", hints.open_world),
    ]
    .into_iter()
    .filter_map(|(key, so)| so.map(|so| (key, New::Bool(so))))
    .collect()
}

/// A page of the resources, as the result of `resources/list`.
pub(super) fn resources(
    server: &Server,
    revision: Revision,
    params: Option<Object<'_>>,
) -> Result<String, Failure<'static>> {
    let (entries, next) = page(server.resources(), server.limits().most_page(), params)?;
    let items = entries
        .iter()
        .map(|resource| resource_of(revision, "uri", resource))
        .collect();
    Ok(listed(
        server,
        revision,
        "resources",
        items,
        next.as_deref(),
    ))
}

/// A page of the templates, as the result of `resources/templates/list`.
pub(super) fn templates(
    server: &Server,
    revision: Revision,
    params: Option<Object<'_>>,
) -> Result<String, Failure<'static>> {
    let (entries, next) = page(server.templates(), server.limits().most_page(), params)?;
    let items = entries
        .iter()
        .map(|template| resource_of(revision, "uriTemplate", template))
        .collect();
    Ok(listed(
        server,
        revision,
        "resourceTemplates",
        items,
        next.as_deref(),
    ))
}

/// One resource or template, as a list names it, its URI under `key`.
fn resource_of<'r>(revision: Revision, key: &'static str, resource: &'r Resource) -> New<'r> {
    let mut members = vec![
        (key, New::String(&resource.uri)),
        ("name", New::String(&resource.name)),
    ];
    members.extend(titled(revision, resource.title.as_deref()));
    members.extend(said("description", resource.description.as_ref()));
    members.extend(said("mimeType", resource.mime.as_ref()));
    New::Object(members)
}

/// A page of the prompts, as the result of `prompts/list`.
pub(super) fn prompts(
    server: &Server,
    revision: Revision,
    params: Option<Object<'_>>,
) -> Result<String, Failure<'static>> {
    let (entries, next) = page(server.prompts(), server.limits().most_page(), params)?;
    let items = entries
        .iter()
        .map(|prompt| prompt_of(revision, prompt))
        .collect();
    Ok(listed(server, revision, "prompts", items, next.as_deref()))
}

/// One prompt, as a list names it: its arguments where it takes any.
fn prompt_of(revision: Revision, prompt: &Prompt) -> New<'_> {
    let mut members = vec![("name", New::String(&prompt.name))];
    members.extend(titled(revision, prompt.title.as_deref()));
    members.extend(said("description", prompt.description.as_ref()));
    if !prompt.arguments.is_empty() {
        let arguments = prompt.arguments.iter().map(argument_of).collect();
        members.push(("arguments", New::Array(arguments)));
    }
    New::Object(members)
}

/// One argument of a prompt, as a list names it.
fn argument_of(argument: &Argument) -> New<'_> {
    let mut members = vec![("name", New::String(&argument.name))];
    members.extend(said("description", argument.description.as_ref()));
    if argument.required {
        members.push(("required", New::Bool(true)));
    }
    New::Object(members)
}
