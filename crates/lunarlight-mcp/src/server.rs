//! What a server offers: its tools, its resources and their templates, and
//! its prompts, each held to the limits as it is given.

use std::time::Duration;

use lunarlight_json::{Options, Value, parse};
use lunarlight_schema::Schema;

use crate::error::{Error, Reason};
use crate::limits::Limits;
use crate::wire::{MOST_COUNTED, squeezed};

/// Who a server is: its name and its version, and a title to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    name: String,
    title: Option<String>,
    version: String,
}

impl Info {
    /// A server named `name`, of `version`.
    #[must_use]
    pub fn new(name: &str, version: &str) -> Self {
        Self {
            name: name.to_owned(),
            title: None,
            version: version.to_owned(),
        }
    }

    /// The same, shown to people as `title`.
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        self.title = Some(title.to_owned());
        self
    }

    /// The name.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// The title, where it has one.
    pub(crate) fn shown(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The version.
    pub(crate) fn version(&self) -> &str {
        &self.version
    }
}

/// What a tool does to the world, said to a client that decides whether to
/// ask a person before it calls the tool.
///
/// A client takes what is left out at the protocol's word, which is the
/// worst of each: the tool changes something, may destroy it, does so once
/// more each time it is called, and reaches beyond the server. They are
/// hints, and a client trusts them as far as it trusts the server, so they
/// stand in the place of no check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hints {
    pub(crate) read_only: Option<bool>,
    pub(crate) destructive: Option<bool>,
    pub(crate) idempotent: Option<bool>,
    pub(crate) open_world: Option<bool>,
}

impl Hints {
    /// No hint.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            read_only: None,
            destructive: None,
            idempotent: None,
            open_world: None,
        }
    }

    /// The same, saying whether the tool changes nothing.
    #[must_use]
    pub const fn read_only(mut self, so: bool) -> Self {
        self.read_only = Some(so);
        self
    }

    /// The same, saying whether the tool may destroy or overwrite what is
    /// there, and does not only add to it.
    #[must_use]
    pub const fn destructive(mut self, so: bool) -> Self {
        self.destructive = Some(so);
        self
    }

    /// The same, saying whether a second call with the same arguments
    /// changes nothing more.
    #[must_use]
    pub const fn idempotent(mut self, so: bool) -> Self {
        self.idempotent = Some(so);
        self
    }

    /// The same, saying whether the tool reaches things the server does not
    /// keep, as a search of the web does.
    #[must_use]
    pub const fn open_world(mut self, so: bool) -> Self {
        self.open_world = Some(so);
        self
    }
}

/// A tool: its name, what it does, the schema of its arguments, and the
/// schema of what it gives where it promises one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    name: String,
    title: Option<String>,
    description: Option<String>,
    input: String,
    formats: bool,
    output: Option<String>,
    hints: Hints,
}

impl Tool {
    /// A tool named `name`, whose arguments meet the JSON Schema `input`.
    /// The schema is read when the tool is given to a server.
    #[must_use]
    pub fn new(name: &str, input: &str) -> Self {
        Self {
            name: name.to_owned(),
            title: None,
            description: None,
            input: input.to_owned(),
            formats: false,
            output: None,
            hints: Hints::new(),
        }
    }

    /// The same, shown to people as `title`.
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        self.title = Some(title.to_owned());
        self
    }

    /// The same, described as `description`.
    #[must_use]
    pub fn description(mut self, description: &str) -> Self {
        self.description = Some(description.to_owned());
        self
    }

    /// The same, a call of which is held to each `format` of its arguments'
    /// schema too, which JSON Schema has say something of a value and refuse
    /// none by default.
    #[must_use]
    pub const fn asserting_formats(mut self) -> Self {
        self.formats = true;
        self
    }

    /// The same, promising that what it gives meets the JSON Schema
    /// `output`.
    #[must_use]
    pub fn output(mut self, output: &str) -> Self {
        self.output = Some(output.to_owned());
        self
    }

    /// The same, saying what it does to the world with `hints`.
    #[must_use]
    pub const fn hints(mut self, hints: Hints) -> Self {
        self.hints = hints;
        self
    }
}

/// A tool a server offers, with its schemas read.
#[derive(Debug)]
pub(crate) struct Offered {
    pub(crate) name: String,
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
    /// The schema of its arguments, on one line.
    pub(crate) input_text: String,
    pub(crate) input: Schema,
    /// The schema of what it gives, on one line, and read.
    pub(crate) output: Option<(String, Schema)>,
    pub(crate) hints: Hints,
}

/// A resource: its URI, its name, and what is said of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub(crate) uri: String,
    pub(crate) name: String,
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) mime: Option<String>,
}

impl Resource {
    /// The resource at `uri`, named `name`.
    #[must_use]
    pub fn new(uri: &str, name: &str) -> Self {
        Self {
            uri: uri.to_owned(),
            name: name.to_owned(),
            title: None,
            description: None,
            mime: None,
        }
    }

    /// The same, shown to people as `title`.
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        self.title = Some(title.to_owned());
        self
    }

    /// The same, described as `description`.
    #[must_use]
    pub fn description(mut self, description: &str) -> Self {
        self.description = Some(description.to_owned());
        self
    }

    /// The same, of the media type `mime`.
    #[must_use]
    pub fn mime(mut self, mime: &str) -> Self {
        self.mime = Some(mime.to_owned());
        self
    }
}

/// A template of resources: a URI template (RFC 6570) a client fills, its
/// name, and what is said of it. It is listed as it is given; which URIs
/// it stands for is the application's to say when one is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template(pub(crate) Resource);

impl Template {
    /// The template `uri`, named `name`.
    #[must_use]
    pub fn new(uri: &str, name: &str) -> Self {
        Self(Resource::new(uri, name))
    }

    /// The same, shown to people as `title`.
    #[must_use]
    pub fn title(self, title: &str) -> Self {
        Self(self.0.title(title))
    }

    /// The same, described as `description`.
    #[must_use]
    pub fn description(self, description: &str) -> Self {
        Self(self.0.description(description))
    }

    /// The same, each of its resources of the media type `mime`.
    #[must_use]
    pub fn mime(self, mime: &str) -> Self {
        Self(self.0.mime(mime))
    }
}

/// An argument a prompt takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Argument {
    pub(crate) name: String,
    pub(crate) description: Option<String>,
    pub(crate) required: bool,
}

impl Argument {
    /// An argument named `name`, which a client may leave out.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            description: None,
            required: false,
        }
    }

    /// The same, described as `description`.
    #[must_use]
    pub fn description(mut self, description: &str) -> Self {
        self.description = Some(description.to_owned());
        self
    }

    /// The same, which a client must give.
    #[must_use]
    pub const fn required(mut self) -> Self {
        self.required = true;
        self
    }
}

/// A prompt: its name, what is said of it, and the arguments it takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    pub(crate) name: String,
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) arguments: Vec<Argument>,
}

impl Prompt {
    /// A prompt named `name`, which takes no arguments.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            title: None,
            description: None,
            arguments: Vec::new(),
        }
    }

    /// The same, shown to people as `title`.
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        self.title = Some(title.to_owned());
        self
    }

    /// The same, described as `description`.
    #[must_use]
    pub fn description(mut self, description: &str) -> Self {
        self.description = Some(description.to_owned());
        self
    }

    /// The same, taking `argument` after those it takes.
    #[must_use]
    pub fn argument(mut self, argument: Argument) -> Self {
        self.arguments.push(argument);
        self
    }
}

/// What a server offers, and who it is.
///
/// It is built once and read by every session, and a server whose lists
/// change is built anew and handed to the sessions in its place. Each
/// entry is held to the limits as it is given, so a server that was built
/// lists nothing a session cannot write.
#[derive(Debug)]
pub struct Server {
    info: Info,
    instructions: Option<String>,
    limits: Limits,
    changing: bool,
    /// How long a client may keep a list, in milliseconds.
    fresh: u64,
    /// Whether what it lists is the same for every client.
    shared: bool,
    tools: Vec<Offered>,
    resources: Vec<Resource>,
    templates: Vec<Resource>,
    prompts: Vec<Prompt>,
}

impl Server {
    /// A server that is `info` and offers nothing yet, within `limits`.
    #[must_use]
    pub const fn new(info: Info, limits: Limits) -> Self {
        Self {
            info,
            instructions: None,
            limits,
            changing: false,
            fresh: 0,
            shared: false,
            tools: Vec::new(),
            resources: Vec::new(),
            templates: Vec::new(),
            prompts: Vec::new(),
        }
    }

    /// The same server, telling a client how to use it with
    /// `instructions`.
    #[must_use]
    pub fn instructions(mut self, instructions: &str) -> Self {
        self.instructions = Some(instructions.to_owned());
        self
    }

    /// The same server, saying that its lists change: it offers tools,
    /// resources and prompts even where it has none yet, and a session
    /// announces a list that changed.
    #[must_use]
    pub const fn changing(mut self) -> Self {
        self.changing = true;
        self
    }

    /// The same server, letting a client keep its lists and what it says of
    /// itself for `time`, to the millisecond. It is written from
    /// `2026-07-28` on. A server that is not told lets a client keep none.
    ///
    /// A time longer than a number holds exactly in every host is cut to
    /// that.
    #[must_use]
    pub fn fresh_for(mut self, time: Duration) -> Self {
        let millis = u64::try_from(time.as_millis()).unwrap_or(MOST_COUNTED);
        self.fresh = millis.min(MOST_COUNTED);
        self
    }

    /// The same server, saying that its lists are the same for every client,
    /// so a cache may keep one for them all. A server that is not told says
    /// that each is its client's own.
    #[must_use]
    pub const fn shared(mut self) -> Self {
        self.shared = true;
        self
    }

    /// The same server, offering `tool` after its tools.
    ///
    /// # Errors
    ///
    /// [`Reason::Name`] where its name is empty, longer than the limits
    /// take or holds a control character, [`Reason::Duplicate`] where a
    /// tool has that name, [`Reason::TooMany`] where the server has as many
    /// tools as the limits take, and [`Reason::Schema`] where a schema of
    /// it is not a JSON Schema object `schema` reads, with the kind of
    /// `schema`'s refusal as its detail.
    pub fn tool(mut self, tool: Tool) -> Result<Self, Error> {
        named(&tool.name, self.limits.most_name())?;
        self.room(self.tools.len())?;
        once(self.tools.iter().all(|held| held.name != tool.name))?;
        let (input_text, mut input) = self.schema(&tool.input)?;
        if tool.formats {
            input = input.asserting_formats();
        }
        let output = match &tool.output {
            Some(output) => Some(self.schema(output)?),
            None => None,
        };
        self.tools.push(Offered {
            name: tool.name,
            title: tool.title,
            description: tool.description,
            input_text,
            input,
            output,
            hints: tool.hints,
        });
        Ok(self)
    }

    /// The same server, offering `resource` after its resources.
    ///
    /// # Errors
    ///
    /// [`Reason::Name`] where its URI or its name is empty, longer than
    /// the limits take or holds a control character, [`Reason::Duplicate`]
    /// where a resource has that URI, and [`Reason::TooMany`] where the
    /// server has as many resources as the limits take.
    pub fn resource(mut self, resource: Resource) -> Result<Self, Error> {
        self.located(&resource, &self.resources)?;
        self.resources.push(resource);
        Ok(self)
    }

    /// The same server, offering `template` after its templates.
    ///
    /// # Errors
    ///
    /// As [`Server::resource`], among the templates.
    pub fn template(mut self, template: Template) -> Result<Self, Error> {
        self.located(&template.0, &self.templates)?;
        self.templates.push(template.0);
        Ok(self)
    }

    /// The same server, offering `prompt` after its prompts.
    ///
    /// # Errors
    ///
    /// [`Reason::Name`] where its name or an argument's is empty, longer
    /// than the limits take or holds a control character,
    /// [`Reason::Duplicate`] where a prompt has that name or two of its
    /// arguments have one, and [`Reason::TooMany`] where the server has as
    /// many prompts, or the prompt more arguments, than the limits take.
    pub fn prompt(mut self, prompt: Prompt) -> Result<Self, Error> {
        named(&prompt.name, self.limits.most_name())?;
        self.room(self.prompts.len())?;
        once(self.prompts.iter().all(|held| held.name != prompt.name))?;
        if prompt.arguments.len() > self.limits.most_entries() {
            return Err(Error::new(Reason::TooMany));
        }
        for (index, argument) in prompt.arguments.iter().enumerate() {
            named(&argument.name, self.limits.most_name())?;
            let mut before = prompt.arguments.iter().take(index);
            once(before.all(|held| held.name != argument.name))?;
        }
        self.prompts.push(prompt);
        Ok(self)
    }

    /// The limits it was built within, which its sessions read within too.
    #[must_use]
    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// Who it is.
    pub(crate) const fn info(&self) -> &Info {
        &self.info
    }

    /// How a client is told to use it, where it says.
    pub(crate) fn told(&self) -> Option<&str> {
        self.instructions.as_deref()
    }

    /// Whether its lists change.
    pub(crate) const fn changes(&self) -> bool {
        self.changing
    }

    /// How long a client may keep a list, in milliseconds.
    pub(crate) const fn fresh(&self) -> u64 {
        self.fresh
    }

    /// Whether what it lists is the same for every client.
    pub(crate) const fn is_shared(&self) -> bool {
        self.shared
    }

    /// Its tools, in the order they were given.
    pub(crate) fn tools(&self) -> &[Offered] {
        &self.tools
    }

    /// Its resources, in the order they were given.
    pub(crate) fn resources(&self) -> &[Resource] {
        &self.resources
    }

    /// Its templates, in the order they were given.
    pub(crate) fn templates(&self) -> &[Resource] {
        &self.templates
    }

    /// Its prompts, in the order they were given.
    pub(crate) fn prompts(&self) -> &[Prompt] {
        &self.prompts
    }

    /// Refuses one more entry where `held` of its kind fill the limits.
    fn room(&self, held: usize) -> Result<(), Error> {
        if held >= self.limits.most_entries() {
            return Err(Error::new(Reason::TooMany));
        }
        Ok(())
    }

    /// Refuses `resource` where its URI or its name cannot be listed, the
    /// list is full, or one of `among` has its URI.
    fn located(&self, resource: &Resource, among: &[Resource]) -> Result<(), Error> {
        named(&resource.uri, self.limits.most_uri())?;
        named(&resource.name, self.limits.most_name())?;
        self.room(among.len())?;
        once(among.iter().all(|held| held.uri != resource.uri))
    }

    /// `text` read as a tool's schema: on one line, and as `schema` reads
    /// it. A schema that is `true` or `false` is refused as well, since the
    /// protocol lists an object.
    fn schema(&self, text: &str) -> Result<(String, Schema), Error> {
        let limits = lunarlight_schema::Limits::default();
        let schema = Schema::read_all("", &[("", text)], &limits)
            .map_err(|error| Error::because(Reason::Schema, error.kind()))?;
        let options = Options::new().limits(self.limits.json());
        let object = parse(text, &options)
            .is_ok_and(|document| matches!(document.root().value(), Value::Object(_)));
        if !object {
            return Err(Error::because(Reason::Schema, "invalid"));
        }
        Ok((squeezed(text), schema))
    }
}

/// Refuses `text` as a name or a URI where it is empty, longer than `most`
/// bytes, or holds a control character, which no list shows and which
/// would end a header or a line it is written into.
fn named(text: &str, most: usize) -> Result<(), Error> {
    if text.is_empty() || text.len() > most || text.chars().any(char::is_control) {
        return Err(Error::new(Reason::Name));
    }
    Ok(())
}

/// Refuses a name where `unique` says another entry has it.
fn once(unique: bool) -> Result<(), Error> {
    if unique {
        Ok(())
    } else {
        Err(Error::new(Reason::Duplicate))
    }
}

#[cfg(test)]
mod tests;
