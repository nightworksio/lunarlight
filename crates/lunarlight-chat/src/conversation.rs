//! What a token may do and what its channel is, read before a post goes
//! to it: the scopes a Slack token was granted, whether its app is
//! installed across an Enterprise Grid organization, and whether the
//! channel is private or open, archived, and shared beyond its workspace;
//! and the server a Discord bot's channel is in, and the permissions the
//! bot holds in the channel, resolved from the server's roles and the
//! channel's overwrites as Discord resolves them.
//!
//! An application that checks its setup asks once what its token lacks,
//! rather than learning it from the first refusal. One that tells one
//! team something meant for it alone asks who else may read the channel
//! first: a channel that is open, or shared with another organization
//! through Slack Connect, is read by more than the team, and an archived
//! one takes no post at all.

use jiff::Timestamp;
use lunarlight_http::{Request, Response};
use lunarlight_json::{Node, Value};

use crate::act::{escaped, segment};
use crate::answer::{MOST_ANSWER_BYTES, member, object};
use crate::error::{Error, Kind};
use crate::history::{
    Account, MOST_PAGE_BYTES, at, flag, list_at, number, optional_list_at, text_at,
};
use crate::target::{Target, Way, snowflake};
use crate::vendor::Vendor;

/// The most bytes of the scopes a Slack token names that are read: many
/// times every scope Slack has, written together, and a longer list is
/// not read as the token's.
pub const MOST_SCOPES_BYTES: usize = 8 * 1024;
/// The header every answer of Slack's Web API names its token's scopes
/// in (<https://docs.slack.dev/authentication/installing-with-oauth/>).
const SLACK_SCOPES: &str = "X-OAuth-Scopes";

impl Account {
    /// The scopes its token was granted, where the vendor said, in the
    /// order it named them: those a Slack `auth.test` answer names in its
    /// `X-OAuth-Scopes` header, so that what a token lacks is known before
    /// a request is refused for it. Nothing for an account kept, or where
    /// the header is not there, longer than [`MOST_SCOPES_BYTES`], or
    /// names a scope not written as Slack writes one: lower-case ASCII
    /// letters, digits, `:`, `.`, `_` and `-`.
    #[must_use]
    pub fn scopes(&self) -> Option<&[String]> {
        self.scopes.as_deref()
    }

    /// Whether its Slack app is installed across an Enterprise Grid
    /// organization, as `auth.test`'s `is_enterprise_install` says, as an
    /// installation's answer does
    /// (<https://docs.slack.dev/authentication/installing-with-oauth/>):
    /// such an app names the workspace of each call, as a target
    /// [`in_team`](Target::in_team) does. Nothing for an account kept, of
    /// another vendor, or where Slack does not say.
    #[must_use]
    pub const fn enterprise_install(&self) -> Option<bool> {
        self.enterprise_install
    }
}

/// The scopes the Slack answer `response` names in its `X-OAuth-Scopes`
/// header, parted by commas, where each is written as a scope is.
pub(crate) fn granted(response: &Response) -> Option<Vec<String>> {
    let named = response.headers.get(SLACK_SCOPES)?.expose();
    if named.len() > MOST_SCOPES_BYTES {
        return None;
    }
    named
        .split(',')
        .map(str::trim)
        .filter(|scope| !scope.is_empty())
        .map(|scope| {
            let written = scope.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b':' | b'.' | b'_' | b'-')
            });
            written.then(|| scope.to_owned())
        })
        .collect()
}

/// What a Slack channel is, as `conversations.info` says
/// (<https://docs.slack.dev/reference/methods/conversations.info/>).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conversation {
    /// What Slack says of it, one bit for each of its flags.
    said: u8,
}

/// The bit of a private channel.
const PRIVATE: u8 = 1;
/// The bit of an archived channel.
const ARCHIVED: u8 = 1 << 1;
/// The bit of a channel shared beyond its workspace.
const SHARED: u8 = 1 << 2;
/// The bit of a channel shared with another organization.
const EXTERNALLY_SHARED: u8 = 1 << 3;
/// The bit of a channel another organization is invited to share.
const PENDING_EXTERNALLY_SHARED: u8 = 1 << 4;
/// The bit of a channel shared across its organization.
const ORG_SHARED: u8 = 1 << 5;

impl Conversation {
    /// Whether Slack says the flag `bit`.
    const fn says(self, bit: u8) -> bool {
        self.said & bit != 0
    }

    /// Whether it is private: read by its members alone, where an open
    /// channel is joined by anyone of its workspace.
    #[must_use]
    pub const fn private(&self) -> bool {
        self.says(PRIVATE)
    }

    /// Whether it is archived, and so takes no post.
    #[must_use]
    pub const fn archived(&self) -> bool {
        self.says(ARCHIVED)
    }

    /// Whether it is shared beyond its workspace, with another workspace
    /// or another organization.
    #[must_use]
    pub const fn shared(&self) -> bool {
        self.says(SHARED)
    }

    /// Whether it is shared with another organization through Slack
    /// Connect.
    #[must_use]
    pub const fn externally_shared(&self) -> bool {
        self.says(EXTERNALLY_SHARED)
    }

    /// Whether another organization is invited to share it through Slack
    /// Connect and has not yet joined: who reads it may grow with nothing
    /// done here.
    #[must_use]
    pub const fn pending_externally_shared(&self) -> bool {
        self.says(PENDING_EXTERNALLY_SHARED)
    }

    /// Whether it is shared with every workspace of its Enterprise Grid
    /// organization.
    #[must_use]
    pub const fn org_shared(&self) -> bool {
        self.says(ORG_SHARED)
    }
}

impl Target {
    /// The request that asks what the target's channel is: Slack's
    /// `conversations.info`, of its workspace where the target is
    /// [`in_team`](Self::in_team), which a bot's token asks with the
    /// `channels:read` scope for an open channel and `groups:read` for a
    /// private one. It reads at most [`MOST_ANSWER_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but Slack's Web API.
    pub fn conversation(&self) -> Result<Request, Error> {
        self.tokened()?;
        let (Way::Api { base, place, .. }, Vendor::Slack) = (&self.way, self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        let url = format!(
            "{base}/conversations.info?channel={}{}",
            escaped(place),
            self.team_query('&'),
        );
        Ok(self.reading(url, MOST_ANSWER_BYTES))
    }

    /// What `response`, the answer to the request
    /// [`conversation`](Self::conversation) wrote, says the channel is.
    ///
    /// Slack names whether a channel is private, archived, shared and
    /// shared with another organization of every channel, and whether it
    /// is shared across its organization or invited to be shared with
    /// another only where it is, so either is false where it is not named.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read), such as [`Kind::AuthFailed`] with Slack's
    /// `missing_scope` and the scope it [`needed`](Error::needed); and
    /// [`Kind::Refused`] with the status where the answer does not name
    /// each of the four Slack names of every channel.
    pub fn read_conversation(&self, response: &Response) -> Result<Conversation, Error> {
        let vendor = self.vendor;
        self.read(response)?;
        let unread =
            || Error::of(Kind::Refused, vendor).answered(response.status, None, None, None);
        let read = response
            .body
            .as_deref()
            .filter(|body| body.len() <= MOST_ANSWER_BYTES)
            .and_then(object)
            .ok_or_else(unread)?;
        let channel = member(&read, "channel").ok_or_else(unread)?;
        let mut said = 0;
        for (name, bit) in [
            ("is_private", PRIVATE),
            ("is_archived", ARCHIVED),
            ("is_shared", SHARED),
            ("is_ext_shared", EXTERNALLY_SHARED),
        ] {
            if flag(&channel, name).ok_or_else(unread)? {
                said |= bit;
            }
        }
        for (name, bit) in [
            ("is_pending_ext_shared", PENDING_EXTERNALLY_SHARED),
            ("is_org_shared", ORG_SHARED),
        ] {
            if flag(&channel, name) == Some(true) {
                said |= bit;
            }
        }
        Ok(Conversation { said })
    }
}

/// A permission Discord grants in a channel that a bot's posts, acts and
/// reads need
/// (<https://discord.com/developers/docs/topics/permissions#permissions-bitwise-permission-flags>).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Permission {
    /// `VIEW_CHANNEL`: to see the channel at all; without it a bot holds
    /// nothing else there.
    ViewChannel,
    /// `SEND_MESSAGES`: to post in the channel and to open a forum's post.
    SendMessages,
    /// `SEND_MESSAGES_IN_THREADS`: to post in a thread, which Send
    /// Messages does not grant.
    SendMessagesInThreads,
    /// `CREATE_PUBLIC_THREADS`: to open a thread from a message.
    CreatePublicThreads,
    /// `MANAGE_THREADS`: to rename, archive and lock a thread, and to pin
    /// a forum's post.
    ManageThreads,
    /// `MANAGE_MESSAGES`: to crosspost another's message and to delete
    /// it.
    ManageMessages,
    /// `PIN_MESSAGES`: to pin and unpin a message.
    PinMessages,
    /// `READ_MESSAGE_HISTORY`: to read the channel's earlier messages and
    /// its pins.
    ReadMessageHistory,
    /// `EMBED_LINKS`: for a link a bot posts to show as an embed.
    EmbedLinks,
    /// `MENTION_EVERYONE`: to ping `@everyone`, `@here` and a role that is
    /// not mentionable.
    MentionEveryone,
    /// `MANAGE_ROLES`: to give and take a server's roles below the bot's
    /// own.
    ManageRoles,
}

impl Permission {
    /// Every permission.
    pub const ALL: [Self; 11] = [
        Self::ViewChannel,
        Self::SendMessages,
        Self::SendMessagesInThreads,
        Self::CreatePublicThreads,
        Self::ManageThreads,
        Self::ManageMessages,
        Self::PinMessages,
        Self::ReadMessageHistory,
        Self::EmbedLinks,
        Self::MentionEveryone,
        Self::ManageRoles,
    ];

    /// The permission's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ViewChannel => "view_channel",
            Self::SendMessages => "send_messages",
            Self::SendMessagesInThreads => "send_messages_in_threads",
            Self::CreatePublicThreads => "create_public_threads",
            Self::ManageThreads => "manage_threads",
            Self::ManageMessages => "manage_messages",
            Self::PinMessages => "pin_messages",
            Self::ReadMessageHistory => "read_message_history",
            Self::EmbedLinks => "embed_links",
            Self::MentionEveryone => "mention_everyone",
            Self::ManageRoles => "manage_roles",
        }
    }

    /// Its bit in a set of Discord's permissions.
    #[must_use]
    pub const fn bit(self) -> u64 {
        1 << match self {
            Self::ViewChannel => 10,
            Self::SendMessages => 11,
            Self::SendMessagesInThreads => 38,
            Self::CreatePublicThreads => 35,
            Self::ManageThreads => 34,
            Self::ManageMessages => 13,
            Self::PinMessages => 51,
            Self::ReadMessageHistory => 16,
            Self::EmbedLinks => 14,
            Self::MentionEveryone => 17,
            Self::ManageRoles => 28,
        }
    }
}

/// `ADMINISTRATOR`, which grants every permission and passes over every
/// overwrite.
pub(crate) const ADMINISTRATOR: u64 = 1 << 3;
/// The permissions that need Send Messages, which a bot denied it holds
/// none of: `MENTION_EVERYONE` (`1 << 17`), `SEND_TTS_MESSAGES`
/// (`1 << 12`), `EMBED_LINKS` (`1 << 14`) and `ATTACH_FILES` (`1 << 15`)
/// (<https://discord.com/developers/docs/topics/permissions#implicit-permissions>).
const SENDING: u64 = 0x2_D000;
/// The channel types of a thread, whose permissions are its parent's
/// (<https://discord.com/developers/docs/resources/channel#channel-object-channel-types>).
const DISCORD_THREADS: [u64; 3] = [10, 11, 12];
/// The type of an overwrite of one member's permissions; `0` is a role's
/// (<https://discord.com/developers/docs/resources/channel#overwrite-object>).
const MEMBER_OVERWRITE: u64 = 1;
/// What a member timed out keeps, until its timeout is over: seeing a
/// channel and reading its history, `VIEW_CHANNEL` (`1 << 10`) and
/// `READ_MESSAGE_HISTORY` (`1 << 16`)
/// (<https://discord.com/developers/docs/topics/permissions#permissions-for-timed-out-members>).
const TIMED_OUT: u64 = 0x1_0400;

/// A set of Discord's permissions: those a bot holds in its target's
/// channel, resolved as Discord resolves them, those a member holds across
/// a server, or those a [`Role`](crate::Role) grants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Permissions {
    /// Discord's bits of them; every bit for the server's owner and an
    /// administrator, where they are a member's.
    bits: u64,
    /// Until when a timeout holds the member back.
    timed_out: Option<Timestamp>,
}

impl Permissions {
    /// The permissions of Discord's bits `bits`, held back by no timeout.
    pub(crate) const fn granting(bits: u64) -> Self {
        Self {
            bits,
            timed_out: None,
        }
    }

    /// Whether `permission` is among them, as every one is where
    /// `ADMINISTRATOR` is.
    #[must_use]
    pub const fn holds(&self, permission: Permission) -> bool {
        self.bits & permission.bit() != 0 || self.bits & ADMINISTRATOR != 0
    }

    /// Discord's bits of them, for a permission that [`Permission`] does
    /// not name: a role's as Discord writes them, and every bit for the
    /// server's owner and a member with `ADMINISTRATOR`.
    #[must_use]
    pub const fn bits(&self) -> u64 {
        self.bits
    }

    /// Until when the bot is timed out, where it is at the time they were
    /// read for: it holds no more than View Channel and Read Message
    /// History until then, so a permission missing here may be one it is
    /// granted, and has again once the timeout is over. Nothing for the
    /// server's owner and an administrator, whom no timeout holds back
    /// (<https://discord.com/developers/docs/topics/permissions#permissions-for-timed-out-members>),
    /// where the timeout is over, and for what a role grants.
    #[must_use]
    pub const fn timed_out(&self) -> Option<Timestamp> {
        self.timed_out
    }
}

/// An overwrite of a channel's: whose, and what it grants and takes away
/// (<https://discord.com/developers/docs/resources/channel#overwrite-object>).
pub(crate) struct Overwrite {
    pub(crate) id: String,
    pub(crate) member: bool,
    pub(crate) allow: u64,
    pub(crate) deny: u64,
}

/// The channel a permissions' answer names, as far as they need it.
pub(crate) struct Channel {
    pub(crate) guild: Option<String>,
    pub(crate) thread: bool,
    pub(crate) overwrites: Vec<Overwrite>,
}

impl Channel {
    /// What it grants and takes away of the role `id`, or of the member
    /// where `member`: nothing where it has no overwrite of theirs.
    pub(crate) fn laying(&self, member: bool, id: &str) -> (u64, u64) {
        self.overwrites
            .iter()
            .find(|overwrite| overwrite.member == member && overwrite.id == id)
            .map_or((0, 0), |overwrite| (overwrite.allow, overwrite.deny))
    }
}

/// The server a permissions' answer names: its owner, and each role's
/// id and permissions.
pub(crate) struct Server {
    pub(crate) owner: Option<String>,
    roles: Vec<(String, u64)>,
}

/// `permissions` with an overwrite laid over them: what it takes away,
/// `deny`, then what it grants, `allow`.
pub(crate) const fn laid(permissions: u64, (allow, deny): (u64, u64)) -> u64 {
    (permissions & !deny) | allow
}

/// Discord's permissions written in the member `name` of `node`, a string
/// of decimal digits.
pub(crate) fn bits(node: &Node<'_>, name: &str) -> Option<u64> {
    let text = text_at(node, name)?;
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// The overwrite `node` writes, of a role or of one member.
fn overwrite(node: &Node<'_>) -> Option<Overwrite> {
    let member = match number(node, "type")? {
        0 => false,
        MEMBER_OVERWRITE => true,
        _ => return None,
    };
    Some(Overwrite {
        id: text_at(node, "id")?.to_owned(),
        member,
        allow: bits(node, "allow")?,
        deny: bits(node, "deny")?,
    })
}

/// The channel the answer `root` names. A channel Discord writes with no
/// overwrites has none, but overwrites written as no list are not read:
/// read as none, they would let in nobody the channel lets in.
pub(crate) fn read_channel(root: &Node<'_>) -> Option<Channel> {
    let overwrites = optional_list_at(root, "permission_overwrites")?
        .iter()
        .map(overwrite)
        .collect::<Option<_>>()?;
    Some(Channel {
        guild: text_at(root, "guild_id").map(str::to_owned),
        thread: DISCORD_THREADS.contains(&number(root, "type")?),
        overwrites,
    })
}

/// The server the answer `root` names, whose roles are a list.
pub(crate) fn read_server(root: &Node<'_>) -> Option<Server> {
    let roles = list_at(root, "roles")?
        .map(|role| {
            Some((
                text_at(&role, "id")?.to_owned(),
                bits(&role, "permissions")?,
            ))
        })
        .collect::<Option<_>>()?;
    Some(Server {
        owner: text_at(root, "owner_id").map(str::to_owned),
        roles,
    })
}

/// The member a permissions' answer names: the ids of the roles it
/// holds, and until when it is timed out, where it is.
pub(crate) struct Member {
    pub(crate) held: Vec<String>,
    timed_out: Option<Timestamp>,
}

impl Member {
    /// `granted`, the permissions the member is granted, as far as it holds
    /// them at `now`: no more than seeing a channel and reading its history
    /// while it is timed out, and until when it is.
    fn holding(&self, granted: u64, now: Timestamp) -> Permissions {
        let timed_out = self.timed_out.filter(|until| *until > now);
        Permissions {
            bits: if timed_out.is_some() {
                granted & TIMED_OUT
            } else {
                granted
            },
            timed_out,
        }
    }
}

/// The member the answer `root` names. A timeout that is not a time is
/// not read, rather than read as none, and roles that are no list are not
/// read as none held.
pub(crate) fn read_member(root: &Node<'_>) -> Option<Member> {
    let held = list_at(root, "roles")?
        .map(|id| id.as_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    let timed_out = match at(root, "communication_disabled_until") {
        Some(until) if !matches!(until.value(), Value::Null) => {
            Some(until.as_str()?.parse::<Timestamp>().ok()?)
        }
        _ => None,
    };
    Some(Member { held, timed_out })
}

/// The permissions the server `server` whose id is `guild` grants the
/// member `bot`, before any channel's overwrites: every one for the
/// server's owner; else `@everyone`'s and those of each role held together,
/// every one where they hold `ADMINISTRATOR`. Nothing where the server has
/// no `@everyone` role, whose id is its own.
fn granted_across(bot: &str, member: &Member, guild: &str, server: &Server) -> Option<u64> {
    if server.owner.as_deref() == Some(bot) {
        return Some(u64::MAX);
    }
    let role = |id: &str| {
        server
            .roles
            .iter()
            .find(|role| role.0 == id)
            .map(|role| role.1)
    };
    // A role the member holds that the server no longer lists grants
    // nothing, as a role deleted grants nothing.
    let base = member
        .held
        .iter()
        .fold(role(guild)?, |base, id| base | role(id).unwrap_or(0));
    Some(if base & ADMINISTRATOR == 0 {
        base
    } else {
        u64::MAX
    })
}

/// The permissions the member `bot` holds across the server at `now`, as
/// [`granted_across`] grants them: a timeout holds back neither the owner
/// nor an administrator.
pub(crate) fn across(
    bot: &str,
    member: &Member,
    guild: &str,
    server: &Server,
    now: Timestamp,
) -> Option<Permissions> {
    let granted = granted_across(bot, member, guild, server)?;
    Some(if granted & ADMINISTRATOR == 0 {
        member.holding(granted, now)
    } else {
        Permissions::granting(granted)
    })
}

/// The permissions the member `bot`, holding the roles `held`, has in the
/// channel `channel` of the server `server` whose id is `guild`, as
/// Discord resolves them
/// (<https://discord.com/developers/docs/topics/permissions#permission-overwrites>):
/// what the server grants, every one for its owner and an administrator,
/// with the channel's overwrites laid over it, `@everyone`'s, those of the
/// roles held together, then the member's own. Without View Channel
/// nothing is left, and without Send Messages nothing that needs it; a
/// member timed out at `now` keeps no more than seeing the channel and
/// reading its history.
/// Nothing where the server has no `@everyone` role, whose id is its own.
fn resolved(
    bot: &str,
    member: &Member,
    guild: &str,
    server: &Server,
    channel: &Channel,
    now: Timestamp,
) -> Option<Permissions> {
    let base = granted_across(bot, member, guild, server)?;
    if base & ADMINISTRATOR != 0 {
        return Some(Permissions::granting(base));
    }
    let roles = member.held.iter().fold((0, 0), |(allow, deny), id| {
        let (granted, taken) = channel.laying(false, id);
        (allow | granted, deny | taken)
    });
    let everyone = laid(base, channel.laying(false, guild));
    let own = laid(laid(everyone, roles), channel.laying(true, bot));
    let held = member.holding(own, now);
    let bits = if held.bits & Permission::ViewChannel.bit() == 0 {
        0
    } else if held.bits & Permission::SendMessages.bit() == 0 {
        held.bits & !SENDING
    } else {
        held.bits
    };
    Some(Permissions { bits, ..held })
}

impl Target {
    /// The requests that ask what a Discord bot, the account `account`,
    /// may do in the target's channel, of the server `guild`, in the order
    /// [`read_permissions`](Self::read_permissions) takes their answers:
    /// the channel, with its overwrites; the server, with its owner and
    /// its roles; and the bot as the server's member, with the roles it
    /// holds. Each reads at most [`MOST_PAGE_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but a Discord bot;
    /// [`Kind::BadId`] where `account` is another vendor's or not written
    /// as Discord writes a user's id, or `guild` not as it writes a
    /// server's.
    pub fn permissions(&self, account: &Account, guild: &str) -> Result<[Request; 3], Error> {
        let (base, place, bot) = self.permitting(account, guild)?;
        let guild = segment(self.vendor, guild)?;
        let bot = segment(self.vendor, bot)?;
        Ok([
            self.reading(format!("{base}/channels/{place}"), MOST_PAGE_BYTES),
            self.reading(format!("{base}/guilds/{guild}"), MOST_PAGE_BYTES),
            self.reading(
                format!("{base}/guilds/{guild}/members/{bot}"),
                MOST_PAGE_BYTES,
            ),
        ])
    }

    /// The permissions the Discord bot `account` holds in the target's
    /// channel of the server `guild` at `now`, from `answers`, those to the
    /// requests [`permissions`](Self::permissions) wrote, in their order.
    /// A bot timed out until after `now` holds no more than View Channel
    /// and Read Message History, unless it owns the server or is an
    /// administrator, and [`timed_out`](Permissions::timed_out) says so.
    ///
    /// # Errors
    ///
    /// Those of [`permissions`](Self::permissions); [`Kind::BadId`] where
    /// the channel is not in the server `guild`; [`Kind::Unsupported`]
    /// where the channel is a thread, whose permissions are its parent
    /// channel's, which a target of the parent asks; a refusal where an
    /// answer is one, as [`read`](Self::read) says it; and
    /// [`Kind::Refused`] where an answer is longer than
    /// [`MOST_PAGE_BYTES`] or does not say what is asked of it, the
    /// server's `@everyone` role among it, or a timeout that is not a time.
    pub fn read_permissions(
        &self,
        account: &Account,
        guild: &str,
        answers: [&Response; 3],
        now: Timestamp,
    ) -> Result<Permissions, Error> {
        let (_, _, bot) = self.permitting(account, guild)?;
        let [channel, server, member] = answers;
        let vendor = self.vendor;
        let read = self.listing(channel, read_channel)?;
        if read.guild.as_deref() != Some(guild) {
            return Err(Error::of(Kind::BadId, vendor));
        }
        if read.thread {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let listed = self.listing(server, read_server)?;
        let held = self.listing(member, read_member)?;
        resolved(bot, &held, guild, &listed, &read, now).ok_or_else(|| {
            Error::of(Kind::Refused, vendor).answered(server.status, None, None, None)
        })
    }

    /// The request that asks which server a Discord bot's channel is in:
    /// the channel itself
    /// (<https://discord.com/developers/docs/resources/channel#get-channel>),
    /// which names its server. A bot that is given its channel alone asks
    /// for the server once, and then asks what the server holds: its
    /// [`permissions`](Self::permissions) there, and a forum's
    /// [`pinned_posts`](Self::pinned_posts). It reads at most
    /// [`MOST_PAGE_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but a Discord bot.
    pub fn guild(&self) -> Result<Request, Error> {
        let (base, place) = self.discord_bot()?;
        Ok(self.reading(format!("{base}/channels/{place}"), MOST_PAGE_BYTES))
    }

    /// The id of the server that `response`, the answer to the request
    /// [`guild`](Self::guild) wrote, says the target's channel is in.
    /// Nothing for a channel in no server, a direct message's, which names
    /// none.
    ///
    /// # Errors
    ///
    /// Those of [`guild`](Self::guild); a refusal where the answer is one,
    /// as [`read`](Self::read) says it; and [`Kind::Refused`] where the
    /// answer is longer than [`MOST_PAGE_BYTES`], is not the target's
    /// channel, or names a server whose id is not written as Discord
    /// writes one.
    pub fn read_guild(&self, response: &Response) -> Result<Option<String>, Error> {
        let (_, place) = self.discord_bot()?;
        self.listing(response, |root| {
            if text_at(root, "id") != Some(place) {
                return None;
            }
            match at(root, "guild_id") {
                Some(named) if !matches!(named.value(), Value::Null) => named
                    .as_str()
                    .filter(|id| snowflake(id))
                    .map(|id| Some(id.to_owned())),
                _ => Some(None),
            }
        })
    }

    /// The base of a Discord bot's API, its channel and the bot's id, where
    /// the target is one, `account` its bot and `guild` a server's id.
    pub(crate) fn permitting<'a>(
        &'a self,
        account: &'a Account,
        guild: &str,
    ) -> Result<(&'a str, &'a str, &'a str), Error> {
        let (_, place) = self.discord_bot()?;
        let (base, bot) = self.serving(account, guild)?;
        Ok((base, place, bot))
    }

    /// The base of a Discord bot's API and the bot's id, where the target
    /// is one, in a channel or in none, `account` its bot and `guild` a
    /// server's id.
    pub(crate) fn serving<'a>(
        &'a self,
        account: &'a Account,
        guild: &str,
    ) -> Result<(&'a str, &'a str), Error> {
        let base = self.discord_api()?;
        let bot = self.owner(account)?;
        if !snowflake(bot) || !snowflake(guild) {
            return Err(Error::of(Kind::BadId, self.vendor));
        }
        Ok((base, bot))
    }
}

#[cfg(test)]
mod tests;
