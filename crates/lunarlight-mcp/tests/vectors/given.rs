//! What a case of `vectors/mcp/` describes, made: a server, an outcome, and
//! a question as a case expects it, as the head of `vectors.rs` writes their
//! shapes. The tests of `lunarlight-mcp-tokio` read the same cases through it.

use std::time::Duration;

use lunarlight_mcp::{
    Argument, Ask, Content, Contents, Error, Hints, Info, Limits, Outcome, Prompt, Prompted,
    Resource, Server, Template, Tool, ToolResult,
};
use lunarlight_testkit::vectors::described::unbase64;
use serde_json::{Value as Json, json};

/// The text `given` holds as `key`, where it holds one.
pub(crate) fn text<'j>(given: &'j Json, key: &str) -> Option<&'j str> {
    given.get(key).and_then(Json::as_str)
}

/// The text `given` holds as `key`, which it has to.
pub(crate) fn word<'j>(given: &'j Json, key: &str) -> &'j str {
    text(given, key).unwrap_or_else(|| panic!("no `{key}` in {given}"))
}

/// The number `given` holds as `key`, where it holds one.
fn count(given: &Json, key: &str) -> Option<usize> {
    let number = given.get(key).and_then(Json::as_u64)?;
    Some(usize::try_from(number).unwrap())
}

/// Each value of the list `given` holds as `key`, none where it holds none.
pub(crate) fn each<'j>(given: &'j Json, key: &str) -> impl Iterator<Item = &'j Json> {
    given
        .get(key)
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
}

type Setter = fn(Limits, usize) -> Limits;

/// The limits `given` says, by the name of the setter of each.
pub(crate) fn limits(given: Option<&Json>) -> Limits {
    let mut limits = Limits::new();
    let Some(given) = given else {
        return limits;
    };
    let setters: [(&str, Setter); 10] = [
        ("bytes", Limits::bytes),
        ("depth", Limits::depth),
        ("entries", Limits::entries),
        ("page", Limits::page),
        ("name", Limits::name),
        ("uri", Limits::uri),
        ("pending", Limits::pending),
        ("batch", Limits::batch),
        ("events", Limits::events),
        ("held", Limits::held),
    ];
    for (key, set) in setters {
        if let Some(bound) = count(given, key) {
            limits = set(limits, bound);
        }
    }
    limits
}

fn resource(given: &Json) -> Resource {
    let mut resource = Resource::new(word(given, "uri"), word(given, "name"));
    if let Some(title) = text(given, "title") {
        resource = resource.title(title);
    }
    if let Some(description) = text(given, "description") {
        resource = resource.description(description);
    }
    if let Some(mime) = text(given, "mime") {
        resource = resource.mime(mime);
    }
    resource
}

fn template(given: &Json) -> Template {
    let mut template = Template::new(word(given, "uri"), word(given, "name"));
    if let Some(title) = text(given, "title") {
        template = template.title(title);
    }
    if let Some(description) = text(given, "description") {
        template = template.description(description);
    }
    if let Some(mime) = text(given, "mime") {
        template = template.mime(mime);
    }
    template
}

fn hints(given: &Json) -> Hints {
    type Say = fn(Hints, bool) -> Hints;
    let each: [(&str, Say); 4] = [
        ("read_only", Hints::read_only),
        ("destructive", Hints::destructive),
        ("idempotent", Hints::idempotent),
        ("open_world", Hints::open_world),
    ];
    each.into_iter().fold(Hints::new(), |hints, (key, say)| {
        match given.get(key).and_then(Json::as_bool) {
            Some(so) => say(hints, so),
            None => hints,
        }
    })
}

fn tool(given: &Json) -> Tool {
    let mut tool = Tool::new(word(given, "name"), word(given, "input"));
    if let Some(title) = text(given, "title") {
        tool = tool.title(title);
    }
    if let Some(description) = text(given, "description") {
        tool = tool.description(description);
    }
    if given.get("formats") == Some(&json!(true)) {
        tool = tool.asserting_formats();
    }
    if let Some(output) = text(given, "output") {
        tool = tool.output(output);
    }
    if let Some(given) = given.get("hints") {
        tool = tool.hints(hints(given));
    }
    tool
}

fn prompt(given: &Json) -> Prompt {
    let mut prompt = Prompt::new(word(given, "name"));
    if let Some(title) = text(given, "title") {
        prompt = prompt.title(title);
    }
    if let Some(description) = text(given, "description") {
        prompt = prompt.description(description);
    }
    for given in each(given, "arguments") {
        let mut argument = Argument::new(word(given, "name"));
        if let Some(description) = text(given, "description") {
            argument = argument.description(description);
        }
        if given.get("required") == Some(&json!(true)) {
            argument = argument.required();
        }
        prompt = prompt.argument(argument);
    }
    prompt
}

/// The server `given` describes, or why it is refused as it is built.
pub(crate) fn server(given: &Json) -> Result<Server, Error> {
    let mut info = Info::new(word(given, "name"), word(given, "version"));
    if let Some(title) = text(given, "title") {
        info = info.title(title);
    }
    let mut server = Server::new(info, limits(given.get("limits")));
    if let Some(instructions) = text(given, "instructions") {
        server = server.instructions(instructions);
    }
    if given.get("changing") == Some(&json!(true)) {
        server = server.changing();
    }
    if let Some(fresh) = given.get("fresh_ms").and_then(Json::as_u64) {
        server = server.fresh_for(Duration::from_millis(fresh));
    }
    if given.get("shared") == Some(&json!(true)) {
        server = server.shared();
    }
    for given in each(given, "tools") {
        server = server.tool(tool(given))?;
    }
    for given in each(given, "resources") {
        server = server.resource(resource(given))?;
    }
    for given in each(given, "templates") {
        server = server.template(template(given))?;
    }
    for given in each(given, "prompts") {
        server = server.prompt(prompt(given))?;
    }
    Ok(server)
}

fn contents(given: &Json) -> Contents {
    let (uri, mime) = (word(given, "uri"), text(given, "mime"));
    match text(given, "blob") {
        Some(blob) => Contents::blob(uri, mime, &unbase64(blob).unwrap()),
        None => Contents::text(uri, mime, word(given, "text")),
    }
}

fn content(given: &Json) -> Content {
    if let Some(said) = text(given, "text") {
        Content::text(said)
    } else if let Some(image) = text(given, "image") {
        Content::image(&unbase64(image).unwrap(), word(given, "mime"))
    } else if let Some(audio) = text(given, "audio") {
        Content::audio(&unbase64(audio).unwrap(), word(given, "mime"))
    } else if let Some(link) = given.get("link") {
        Content::link(word(link, "uri"), word(link, "name"), text(link, "mime"))
    } else {
        Content::embedded(contents(&given["embedded"]))
    }
}

/// The outcome `given` describes.
pub(crate) fn outcome(given: &Json) -> Outcome {
    if let Some(tool) = given.get("tool") {
        let mut result = ToolResult::new(each(tool, "content").map(content).collect());
        if let Some(structured) = text(tool, "structured") {
            result = result.structured(structured);
        }
        if tool.get("failed") == Some(&json!(true)) {
            result = result.failed();
        }
        Outcome::Tool(result)
    } else if given.get("resource").is_some() {
        Outcome::Resource(each(given, "resource").map(contents).collect())
    } else if let Some(prompt) = given.get("prompt") {
        let mut prompted = Prompted::new();
        if let Some(description) = text(prompt, "description") {
            prompted = prompted.description(description);
        }
        for message in each(prompt, "messages") {
            let block = content(&message["content"]);
            prompted = match word(message, "role") {
                "assistant" => prompted.assistant(block),
                _ => prompted.user(block),
            };
        }
        Outcome::Prompt(prompted)
    } else if given == &json!("not_found") {
        Outcome::NotFound
    } else {
        Outcome::Failed
    }
}

/// What the application is asked, as a vector expects it but for its ticket.
pub(crate) fn question(ask: &Ask, progress: bool) -> Json {
    let (kind, what) = match ask {
        Ask::Tool { name, arguments } => ("tool", json!({ "name": name, "arguments": arguments })),
        Ask::Resource { uri } => ("resource", json!({ "uri": uri })),
        Ask::Prompt { name, arguments } => {
            ("prompt", json!({ "name": name, "arguments": arguments }))
        }
        _ => panic!("a question this runner does not know"),
    };
    let mut asked = json!({ "progress": progress });
    asked[kind] = what;
    asked
}
