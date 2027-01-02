//! The commands a Discord application registers, and the roles a bot
//! gives, takes and makes.
//!
//! An application's commands are registered as a whole: the request that
//! registers them replaces every command it registered before, where they
//! are registered, in one server or in every one, so a command dropped from
//! the list is gone and one kept keeps its id
//! (<https://discord.com/developers/docs/interactions/application-commands#bulk-overwrite-global-application-commands>).

use lunarlight_http::{Method, Request, Response};
use lunarlight_json::{Limits, New, Node, Options, parse_unique};
use lunarlight_secret::SecretText;

use crate::act::{escaped, segment, under};
use crate::answer::{MOST_ANSWER_BYTES, object, signed};
use crate::conversation::{Permissions, bits};
use crate::error::{Error, Kind};
use crate::history::{flag, items, text_at};
use crate::target::{Target, snowflake};
use crate::vendor::Vendor;

/// The most characters of a command's or an option's name
/// (<https://discord.com/developers/docs/interactions/application-commands#application-command-object-application-command-naming>).
pub const MOST_COMMAND_NAME_CHARS: usize = 32;
/// The most characters of a command's or an option's description
/// (<https://discord.com/developers/docs/interactions/application-commands#application-command-object-application-command-structure>).
pub const MOST_COMMAND_DESCRIPTION_CHARS: usize = 100;
/// The most options, or subcommands, a command takes (same page).
pub const MOST_OPTIONS: usize = 25;
/// The most commands an application registers in one place: 100 typed
/// as text, in every server or in one
/// (<https://discord.com/developers/docs/interactions/application-commands#registering-a-command>).
pub const MOST_COMMANDS: usize = 100;
/// The most characters of the reason a server's audit log keeps for what a
/// bot did, counted as the reason is written and not as it is encoded.
///
/// Discord gives the entry's `reason` 1 to 512 characters, and the header it
/// is read from "1-512 URL-encoded UTF-8 characters"
/// (<https://discord.com/developers/docs/resources/audit-log#audit-log-entry-object>).
/// It does not say outright whether the header is counted before its encoding
/// or after. This is the first, which is the entry's own bound. A reason
/// whose encoding is longer, as one in another script soon is, may therefore
/// be refused by Discord, as [`Kind::Refused`], and the act with it: a caller
/// that cannot have that keeps its reason short.
pub const MOST_REASON_CHARS: usize = 512;
/// The header Discord reads that reason from (same page).
const AUDIT_REASON: &str = "X-Audit-Log-Reason";
/// The most characters of a role's name
/// (<https://discord.com/developers/docs/topics/permissions#role-object>).
pub const MOST_ROLE_NAME_CHARS: usize = 100;
/// The most bytes of the list of a server's roles that is read: a server
/// holds at most 250 roles, each a few hundred bytes as Discord writes it.
pub const MOST_ROLES_BYTES: usize = 512 * 1024;

/// A command typed as text, `CHAT_INPUT`, and a subcommand: the types of a
/// command and of an option that holds one
/// (<https://discord.com/developers/docs/interactions/application-commands#application-command-object-application-command-option-type>).
const CHAT_INPUT: u8 = 1;
/// How deep the list of a server's roles is read: each role's members are
/// at most two objects below the list.
const MOST_ROLES_DEPTH: usize = 8;

/// What an option of a command takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Takes {
    /// A text, Discord's `STRING`.
    Text,
    /// A whole number, Discord's `INTEGER`.
    Integer,
    /// True or false, Discord's `BOOLEAN`.
    Boolean,
}

impl Takes {
    /// Every kind, in the order they are declared.
    pub const ALL: [Self; 3] = [Self::Text, Self::Integer, Self::Boolean];

    /// The kind's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Integer => "integer",
            Self::Boolean => "boolean",
        }
    }

    /// The option's type, as Discord numbers it.
    const fn discord(self) -> u8 {
        match self {
            Self::Text => 3,
            Self::Integer => 4,
            Self::Boolean => 5,
        }
    }
}

/// An option of a command: what it takes, its name and its description,
/// whether it must be given, and whether the application completes what
/// is typed into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    takes: Takes,
    name: String,
    description: String,
    required: bool,
    autocomplete: bool,
}

impl Choice {
    /// An option named `name` that takes a text, described as
    /// `description`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `name` or `description` is not one Discord
    /// takes, as [`Registered::new`] says.
    pub fn text(name: &str, description: &str) -> Result<Self, Error> {
        Self::new(Takes::Text, name, description)
    }

    /// An option that takes a whole number, as [`text`](Self::text) one
    /// that takes a text.
    ///
    /// # Errors
    ///
    /// As [`text`](Self::text).
    pub fn integer(name: &str, description: &str) -> Result<Self, Error> {
        Self::new(Takes::Integer, name, description)
    }

    /// An option that takes true or false, as [`text`](Self::text) one
    /// that takes a text.
    ///
    /// # Errors
    ///
    /// As [`text`](Self::text).
    pub fn boolean(name: &str, description: &str) -> Result<Self, Error> {
        Self::new(Takes::Boolean, name, description)
    }

    /// An option that takes `takes`.
    fn new(takes: Takes, name: &str, description: &str) -> Result<Self, Error> {
        Ok(Self {
            takes,
            name: named(name)?.to_owned(),
            description: described(description)?.to_owned(),
            required: false,
            autocomplete: false,
        })
    }

    /// The same option, which must be given. Discord lists the options that
    /// must be given before the rest, so they are written first.
    #[must_use]
    pub fn required(self) -> Self {
        Self {
            required: true,
            ..self
        }
    }

    /// The same option, whose application is asked for the choices that
    /// complete what is typed into it, as an interaction of its own.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for an option that takes true or false, which
    /// Discord completes itself.
    pub fn autocomplete(self) -> Result<Self, Error> {
        if self.takes == Takes::Boolean {
            return Err(Error::of(Kind::Unsupported, Vendor::Discord));
        }
        Ok(Self {
            autocomplete: true,
            ..self
        })
    }

    /// What it takes.
    #[must_use]
    pub const fn takes(&self) -> Takes {
        self.takes
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its description.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Whether it must be given.
    #[must_use]
    pub const fn is_required(&self) -> bool {
        self.required
    }

    /// Whether its application completes what is typed into it.
    #[must_use]
    pub const fn completes(&self) -> bool {
        self.autocomplete
    }

    /// The option as Discord registers it.
    fn written(&self) -> New<'_> {
        let mut members = vec![
            ("type", New::from(self.takes.discord())),
            ("name", New::String(&self.name)),
            ("description", New::String(&self.description)),
            ("required", New::Bool(self.required)),
        ];
        if self.autocomplete {
            members.push(("autocomplete", New::Bool(true)));
        }
        New::Object(members)
    }
}

/// A command a Discord application registers, typed as text: its name, its
/// description, and either the options it takes or its subcommands, each
/// a command of its own with options of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    name: String,
    description: String,
    options: Vec<Choice>,
    subcommands: Vec<Registered>,
}

impl Registered {
    /// The command `name`, described as `description`, taking nothing yet.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `name` is not one Discord takes: 1 to
    /// [`MOST_COMMAND_NAME_CHARS`] letters, digits, `-`, `_` and `'`, none
    /// of them upper case; or `description` is not: blank, longer than
    /// [`MOST_COMMAND_DESCRIPTION_CHARS`], or holding a control character.
    pub fn new(name: &str, description: &str) -> Result<Self, Error> {
        Ok(Self {
            name: named(name)?.to_owned(),
            description: described(description)?.to_owned(),
            options: Vec::new(),
            subcommands: Vec::new(),
        })
    }

    /// The same command, taking `choice` after the options it takes.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a command with subcommands, whose options
    /// are theirs; [`Kind::BadName`] where it takes an option of that name
    /// already; [`Kind::TooManyChoices`] where it takes
    /// [`MOST_OPTIONS`] already.
    pub fn option(mut self, choice: Choice) -> Result<Self, Error> {
        if !self.subcommands.is_empty() {
            return Err(Error::of(Kind::Unsupported, Vendor::Discord));
        }
        let names = self.options.iter().map(Choice::name);
        held(names, choice.name(), self.options.len())?;
        self.options.push(choice);
        Ok(self)
    }

    /// The same command, with the subcommand `subcommand` after those it
    /// has.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a command that takes options of its own,
    /// or where `subcommand` has subcommands of its own;
    /// [`Kind::BadName`] where it has a subcommand of that name already;
    /// [`Kind::TooManyChoices`] where it has [`MOST_OPTIONS`] already.
    pub fn subcommand(mut self, subcommand: Self) -> Result<Self, Error> {
        if !self.options.is_empty() || !subcommand.subcommands.is_empty() {
            return Err(Error::of(Kind::Unsupported, Vendor::Discord));
        }
        let names = self.subcommands.iter().map(Self::name);
        held(names, subcommand.name(), self.subcommands.len())?;
        self.subcommands.push(subcommand);
        Ok(self)
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its description.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// The options it takes, in order.
    #[must_use]
    pub fn options(&self) -> &[Choice] {
        &self.options
    }

    /// Its subcommands, in order.
    #[must_use]
    pub fn subcommands(&self) -> &[Self] {
        &self.subcommands
    }

    /// The command as Discord registers it, or as an option of the command
    /// it is a subcommand of where `sub`: its options that must be given
    /// first, each kind in the order they were added.
    fn written(&self, sub: bool) -> New<'_> {
        let options: Vec<New<'_>> = if self.subcommands.is_empty() {
            let (required, rest): (Vec<&Choice>, Vec<&Choice>) =
                self.options.iter().partition(|choice| choice.required);
            required
                .into_iter()
                .chain(rest)
                .map(Choice::written)
                .collect()
        } else {
            self.subcommands
                .iter()
                .map(|subcommand| subcommand.written(true))
                .collect()
        };
        New::Object(vec![
            ("type", New::from(if sub { 1 } else { CHAT_INPUT })),
            ("name", New::String(&self.name)),
            ("description", New::String(&self.description)),
            ("options", New::Array(options)),
        ])
    }
}

/// A role in a Discord server, as Discord describes it
/// (<https://discord.com/developers/docs/topics/permissions#role-object>):
/// its id and its name, what it grants its holders, where it stands among
/// the server's roles, and who may mention and give it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Role {
    id: String,
    name: String,
    permissions: Permissions,
    position: i64,
    mentionable: bool,
    managed: bool,
}

impl Role {
    /// Its id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Its name, as the server names it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What it grants whoever holds it across the server, beside what
    /// `@everyone` grants: a channel's overwrites may take it away there.
    #[must_use]
    pub const fn permissions(&self) -> Permissions {
        self.permissions
    }

    /// Where it stands among the server's roles, `@everyone` at 0 and a
    /// higher one above a lower. Two roles may stand at one position,
    /// which Discord then orders by their ids.
    #[must_use]
    pub const fn position(&self) -> i64 {
        self.position
    }

    /// Whether anyone may mention it. One that is not mentionable is pinged
    /// by who holds [`MentionEveryone`](crate::Permission::MentionEveryone)
    /// in the channel alone.
    #[must_use]
    pub const fn mentionable(&self) -> bool {
        self.mentionable
    }

    /// Whether an integration manages it, such as a bot's own role: nobody
    /// gives or takes it by hand.
    #[must_use]
    pub const fn managed(&self) -> bool {
        self.managed
    }

    /// The role `read` describes, where it says each of what Discord
    /// documents of every role, its id written as Discord writes one.
    pub(crate) fn read(read: &Node<'_>) -> Option<Self> {
        Some(Self {
            id: text_at(read, "id").filter(|id| snowflake(id))?.to_owned(),
            name: text_at(read, "name")?.to_owned(),
            permissions: Permissions::granting(bits(read, "permissions")?),
            position: signed(read, "position")?,
            mentionable: flag(read, "mentionable")?,
            managed: flag(read, "managed")?,
        })
    }
}

impl Target {
    /// The request that registers `commands` as every command typed as
    /// text that the Discord application `application` has, in the server
    /// `guild` where one is named and in every server where not, in place
    /// of those it had there
    /// (<https://discord.com/developers/docs/interactions/application-commands#bulk-overwrite-global-application-commands>).
    /// Its answer is read by [`read_done`](Self::read_done).
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Discord bot, whose
    /// token alone registers its application's commands; [`Kind::BadId`]
    /// where `application` or `guild` is not written as Discord writes an
    /// id; [`Kind::BadName`] where two commands share a name;
    /// [`Kind::TooManyChoices`] for more than [`MOST_COMMANDS`].
    pub fn register(
        &self,
        application: &str,
        commands: &[Registered],
        guild: Option<&str>,
    ) -> Result<Request, Error> {
        let base = self.discord_api()?;
        let application = self.discord_id(application)?;
        let path = match guild {
            Some(guild) => format!(
                "applications/{application}/guilds/{}/commands",
                self.discord_id(guild)?
            ),
            None => format!("applications/{application}/commands"),
        };
        if commands.len() > MOST_COMMANDS {
            return Err(
                Error::of(Kind::TooManyChoices, self.vendor).sized(commands.len(), MOST_COMMANDS)
            );
        }
        for (index, command) in commands.iter().enumerate() {
            let before = commands.iter().take(index).map(Registered::name);
            held(before, command.name(), 0)?;
        }
        let body = New::Array(
            commands
                .iter()
                .map(|command| command.written(false))
                .collect(),
        );
        Ok(self.sent(under(Method::Put, base, &path), Some(body.compact())))
    }

    /// The request that gives the member `user` of the server `guild` the
    /// role `role`
    /// (<https://discord.com/developers/docs/resources/guild#add-guild-member-role>).
    /// Its answer is read by [`read_done`](Self::read_done).
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Discord bot;
    /// [`Kind::BadId`] where an id is not written as Discord writes one.
    pub fn give_role(&self, guild: &str, user: &str, role: &str) -> Result<Request, Error> {
        self.member_role(Method::Put, guild, user, role)
    }

    /// The request that takes the role `role` from the member `user` of
    /// the server `guild`
    /// (<https://discord.com/developers/docs/resources/guild#remove-guild-member-role>).
    ///
    /// # Errors
    ///
    /// As [`give_role`](Self::give_role).
    pub fn take_role(&self, guild: &str, user: &str, role: &str) -> Result<Request, Error> {
        self.member_role(Method::Delete, guild, user, role)
    }

    /// `request`, one this target wrote, naming `reason` as why it is done,
    /// which Discord keeps in the server's audit log beside who did it and
    /// shows whoever reads the log
    /// (<https://discord.com/developers/docs/resources/audit-log#audit-log-entry-object>):
    /// a role [given](Self::give_role), [taken](Self::take_role) or
    /// [made](Self::create_role), a message pinned or deleted, a thread
    /// opened or changed. A request that changes nothing the log keeps
    /// carries it for nothing.
    ///
    /// It is percent-encoded, as Discord asks, so a reason of any script is
    /// kept as it is written, and takes the place of one the request named.
    /// One whose encoding is past [`MOST_REASON_CHARS`] may be refused by
    /// Discord, as that says, and the act is then not done.
    ///
    /// ```
    /// use lunarlight_chat::Target;
    /// use lunarlight_secret::Secret;
    ///
    /// let bot = Target::discord(Secret::new("token".to_owned()), "1")?;
    /// let request = bot.reasoned(bot.give_role("2", "3", "4")?, "Asked with /follow")?;
    /// let named = request.headers.get("X-Audit-Log-Reason");
    /// assert_eq!(named.map(|value| value.expose().to_string()).as_deref(), Some("Asked%20with%20%2Ffollow"));
    /// # Ok::<(), lunarlight_chat::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Discord bot;
    /// [`Kind::BadReason`] where `reason` is blank or holds a control
    /// character, or, with the [`sizes`](Error::sizes), is longer than
    /// [`MOST_REASON_CHARS`].
    pub fn reasoned(&self, request: Request, reason: &str) -> Result<Request, Error> {
        self.discord_api()?;
        let count = reason.chars().count();
        if count > MOST_REASON_CHARS {
            return Err(Error::of(Kind::BadReason, self.vendor).sized(count, MOST_REASON_CHARS));
        }
        if !shown(reason, MOST_REASON_CHARS) {
            return Err(Error::of(Kind::BadReason, self.vendor));
        }
        Ok(request.replacing(AUDIT_REASON, SecretText::plain(escaped(reason))))
    }

    /// The request that lists the roles of the server `guild`, read by
    /// [`read_roles`](Self::read_roles), reading at most
    /// [`MOST_ROLES_BYTES`] of its answer
    /// (<https://discord.com/developers/docs/resources/guild#get-guild-roles>).
    ///
    /// # Errors
    ///
    /// As [`give_role`](Self::give_role).
    pub fn roles(&self, guild: &str) -> Result<Request, Error> {
        let base = self.discord_api()?;
        let guild = self.discord_id(guild)?;
        Ok(self.reading(format!("{base}/guilds/{guild}/roles"), MOST_ROLES_BYTES))
    }

    /// The roles `response`, the answer to the request
    /// [`roles`](Self::roles) wrote, lists, in the order it lists them.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) for a refusal; [`Kind::Refused`] for an
    /// answer that is not a list in JSON of at most [`MOST_ROLES_BYTES`],
    /// names a member twice, or lists what does not say of a role what
    /// Discord says of each, as a role left out would read as one the
    /// server does not have; [`Kind::Unsupported`] as
    /// [`give_role`](Self::give_role).
    pub fn read_roles(&self, response: &Response) -> Result<Vec<Role>, Error> {
        self.discord_api()?;
        if !response.succeeded() {
            self.read(response)?;
        }
        let unread =
            || Error::of(Kind::Refused, self.vendor).answered(response.status, None, None, None);
        let text = response
            .body
            .as_deref()
            .filter(|body| body.len() <= MOST_ROLES_BYTES)
            .and_then(|body| std::str::from_utf8(body).ok())
            .ok_or_else(unread)?;
        let limits = Limits::default()
            .bytes(MOST_ROLES_BYTES)
            .depth(MOST_ROLES_DEPTH);
        let read = parse_unique(text, &Options::new().limits(limits)).map_err(|_| unread())?;
        items(&read.root())
            .ok_or_else(unread)?
            .map(|role| Role::read(&role))
            .collect::<Option<_>>()
            .ok_or_else(unread)
    }

    /// The request that makes a role named `name` in the server `guild`,
    /// which anyone may mention, since a role a bot makes is made to be
    /// mentioned, read by [`read_role`](Self::read_role)
    /// (<https://discord.com/developers/docs/resources/guild#create-guild-role>).
    ///
    /// # Errors
    ///
    /// As [`give_role`](Self::give_role); [`Kind::BadName`] where `name` is
    /// blank, longer than [`MOST_ROLE_NAME_CHARS`], or holds a control
    /// character.
    pub fn create_role(&self, guild: &str, name: &str) -> Result<Request, Error> {
        let base = self.discord_api()?;
        let guild = self.discord_id(guild)?;
        if !shown(name, MOST_ROLE_NAME_CHARS) {
            return Err(Error::of(Kind::BadName, self.vendor));
        }
        let body = New::Object(vec![
            ("name", New::String(name)),
            ("mentionable", New::Bool(true)),
        ]);
        let path = format!("guilds/{guild}/roles");
        Ok(self.sent(under(Method::Post, base, &path), Some(body.compact())))
    }

    /// The role `response`, the answer to the request
    /// [`create_role`](Self::create_role) wrote, made.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) for a refusal; [`Kind::Refused`] for an
    /// answer that names no role; [`Kind::Unsupported`] as
    /// [`give_role`](Self::give_role).
    pub fn read_role(&self, response: &Response) -> Result<Role, Error> {
        self.discord_api()?;
        self.read(response)?;
        response
            .body
            .as_deref()
            .filter(|body| body.len() <= MOST_ANSWER_BYTES)
            .and_then(object)
            .and_then(|read| Role::read(&read.root()))
            .ok_or_else(|| {
                Error::of(Kind::Refused, self.vendor).answered(response.status, None, None, None)
            })
    }

    /// What `response`, the answer to a request that names no message,
    /// says: done, or why not. Such are [`register`](Self::register),
    /// [`give_role`](Self::give_role) and [`take_role`](Self::take_role).
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read).
    pub fn read_done(&self, response: &Response) -> Result<(), Error> {
        self.read(response).map(|_| ())
    }

    /// The request of `method` for the role `role` of the member `user` of
    /// the server `guild`.
    fn member_role(
        &self,
        method: Method,
        guild: &str,
        user: &str,
        role: &str,
    ) -> Result<Request, Error> {
        let base = self.discord_api()?;
        let path = format!(
            "guilds/{}/members/{}/roles/{}",
            self.discord_id(guild)?,
            self.discord_id(user)?,
            self.discord_id(role)?
        );
        Ok(self.sent(under(method, base, &path), None))
    }

    /// The base of the API of a Discord bot, in a channel or in none.
    pub(crate) fn discord_api(&self) -> Result<&str, Error> {
        self.tokened()?;
        self.api_base()
            .filter(|_| self.vendor == Vendor::Discord)
            .ok_or_else(|| Error::of(Kind::Unsupported, self.vendor))
    }

    /// `id`, as one segment of a path, where it is written as Discord
    /// writes an id.
    fn discord_id(&self, id: &str) -> Result<String, Error> {
        if snowflake(id) {
            segment(self.vendor, id)
        } else {
            Err(Error::of(Kind::BadId, self.vendor))
        }
    }
}

/// `name`, where Discord takes it as a command's or an option's: 1 to
/// [`MOST_COMMAND_NAME_CHARS`] letters, digits, `-`, `_` and `'`, none of
/// them upper case, as Discord's own pattern for a name takes them.
fn named(name: &str) -> Result<&str, Error> {
    let taken = (1..=MOST_COMMAND_NAME_CHARS).contains(&name.chars().count())
        && name.chars().all(|character| {
            (character.is_alphanumeric() || "-_'".contains(character)) && !character.is_uppercase()
        });
    taken
        .then_some(name)
        .ok_or_else(|| Error::of(Kind::BadName, Vendor::Discord))
}

/// `description`, where Discord takes it as a command's or an option's.
fn described(description: &str) -> Result<&str, Error> {
    shown(description, MOST_COMMAND_DESCRIPTION_CHARS)
        .then_some(description)
        .ok_or_else(|| Error::of(Kind::BadName, Vendor::Discord))
}

/// Whether `text` is shown as a name is: not blank, at most `most`
/// characters, and no control character among them.
fn shown(text: &str, most: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= most && !text.chars().any(char::is_control)
}

/// Whether one more named `name` may be added after `count` named
/// `names`: none of them is named so, and fewer than [`MOST_OPTIONS`] are
/// there, where `count` counts them.
fn held<'n>(
    mut names: impl Iterator<Item = &'n str>,
    name: &str,
    count: usize,
) -> Result<(), Error> {
    if names.any(|held| held == name) {
        return Err(Error::of(Kind::BadName, Vendor::Discord));
    }
    if count >= MOST_OPTIONS {
        let more = count.saturating_add(1);
        return Err(Error::of(Kind::TooManyChoices, Vendor::Discord).sized(more, MOST_OPTIONS));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
