//! Who may view a Discord channel: everyone in its server, the holders of
//! a role, a member let in alone, and whoever joins the server and picks a
//! role as they do.
//!
//! An application that tells one team something meant for it alone asks who
//! else may read the channel first. Discord names no such list. It follows
//! from what the server's roles grant, what the channel's overwrites grant
//! and take away, and what the server's onboarding hands to a new member,
//! each read from Discord and resolved here. Which of those viewers are
//! expected is the caller's to say.

use lunarlight_http::{Request, Response};
use lunarlight_json::Node;

use crate::act::segment;
use crate::commands::Role;
use crate::conversation::{ADMINISTRATOR, Channel, Permission, laid, read_channel};
use crate::error::{Error, Kind};
use crate::history::{MOST_PAGE_BYTES, flag, list_at, text_at};
use crate::standing::read_guild_roles;
use crate::target::{Target, snowflake};

/// Who may view a Discord channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viewers {
    owner: String,
    everyone: bool,
    roles: Vec<Role>,
    server_roles: Vec<Role>,
    members: Vec<String>,
    onboarding: Onboarding,
}

/// What a server's onboarding hands to whoever joins, as far as a channel's
/// viewers need it
/// (<https://discord.com/developers/docs/resources/guild#guild-onboarding-object>).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Onboarding {
    enabled: bool,
    /// Whether it shows the channel.
    shown: bool,
    /// The roles its options give.
    handed: Vec<String>,
}

impl Viewers {
    /// The server's owner, by their id, who views every channel.
    #[must_use]
    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// Whether every member of the server may view it, as its `@everyone`
    /// may, but for one whose own overwrite, or a role's, takes it away.
    #[must_use]
    pub const fn everyone(&self) -> bool {
        self.everyone
    }

    /// The roles whose holders may view it, `@everyone` left out: each one
    /// that, held alone, lets a member view it, in the order Discord lists
    /// them. A member who holds two may be kept out by the other, and no
    /// member is let in by two roles where neither lets them in alone, so
    /// whoever views it is the owner, holds one of these, is one of
    /// [`members`](Self::members), or is let in with
    /// [`everyone`](Self::everyone).
    #[must_use]
    pub fn roles(&self) -> &[Role] {
        &self.roles
    }

    /// Every role of the server, `@everyone` among them, in the order
    /// Discord lists them, as the server's answer described them, whether
    /// or not they view the channel: what [`Target::read_standing`] reads
    /// too, so a caller that asks both learns the server's roles once.
    ///
    /// They were read with the rest of the server's answer, of at most
    /// [`MOST_PAGE_BYTES`]: a server whose roles take more than that has no
    /// viewers read, as [`Target::read_viewers`] says, and never one with
    /// part of its roles.
    #[must_use]
    pub fn server_roles(&self) -> &[Role] {
        &self.server_roles
    }

    /// The members an overwrite of their own lets view it, by their ids.
    #[must_use]
    pub fn members(&self) -> &[String] {
        &self.members
    }

    /// Whether the server's onboarding is on, and so in effect. One that is
    /// off is read all the same, as turning it on is all it takes.
    #[must_use]
    pub const fn onboards(&self) -> bool {
        self.onboarding.enabled
    }

    /// Whether the server's onboarding names the channel: as one each new
    /// member is opted into, or as one an option adds a member to.
    #[must_use]
    pub const fn shown_on_joining(&self) -> bool {
        self.onboarding.shown
    }

    /// Those of its [`roles`](Self::roles) that an option of the server's
    /// onboarding gives, so that whoever joins may take one and view it.
    pub fn roles_on_joining(&self) -> impl Iterator<Item = &Role> {
        self.roles
            .iter()
            .filter(|role| self.onboarding.handed.iter().any(|id| id == role.id()))
    }
}

/// Who may view the channel `channel` of the server `guild`, whose roles
/// are `roles`: whether everyone, and which other roles. Nothing where the
/// server has no `@everyone` role, whose id is its own.
///
/// A role is resolved as a member who holds it alone is
/// (<https://discord.com/developers/docs/topics/permissions#permission-overwrites>):
/// what it grants with what `@everyone` grants, all of it where that holds
/// `ADMINISTRATOR`, then the channel's overwrite of `@everyone`, then that
/// of the role. A channel synced with its category holds a copy of its
/// overwrites, so the channel's own are all there are.
fn viewing(channel: &Channel, guild: &str, roles: Vec<Role>) -> Option<(bool, Vec<Role>)> {
    let view = Permission::ViewChannel.bit();
    let everyone = roles
        .iter()
        .find(|role| role.id() == guild)
        .map(|role| role.permissions().bits())?;
    let sees = |granted: u64, own: (u64, u64)| {
        let resolved = laid(laid(granted, channel.laying(false, guild)), own);
        granted & ADMINISTRATOR != 0 || resolved & view != 0
    };
    let seeing = roles
        .into_iter()
        .filter(|role| role.id() != guild)
        .filter(|role| {
            let granted = everyone | role.permissions().bits();
            sees(granted, channel.laying(false, role.id()))
        })
        .collect();
    Some((sees(everyone, (0, 0)), seeing))
}

/// The members an overwrite of `channel` lets view it, each of whose ids is
/// written as Discord writes one.
fn let_in(channel: &Channel) -> Option<Vec<String>> {
    channel
        .overwrites
        .iter()
        .filter(|overwrite| overwrite.member)
        .filter(|overwrite| overwrite.allow & Permission::ViewChannel.bit() != 0)
        .map(|overwrite| snowflake(&overwrite.id).then(|| overwrite.id.clone()))
        .collect()
}

/// The ids the list `name` of `node` holds, where it is a list of texts.
fn ids(node: &Node<'_>, name: &str) -> Option<Vec<String>> {
    list_at(node, name)?
        .map(|id| id.as_str().map(ToOwned::to_owned))
        .collect()
}

/// The onboarding of the server `guild` that the answer `root` describes,
/// as far as the channel `place` needs it. Each list is one Discord always
/// gives, so an answer that leaves one out is not read as one that hands
/// out nothing.
fn read_onboarding(root: &Node<'_>, guild: &str, place: &str) -> Option<Onboarding> {
    if text_at(root, "guild_id") != Some(guild) {
        return None;
    }
    let mut channels = ids(root, "default_channel_ids")?;
    let mut handed = Vec::new();
    for prompt in list_at(root, "prompts")? {
        for option in list_at(&prompt, "options")? {
            channels.extend(ids(&option, "channel_ids")?);
            handed.extend(ids(&option, "role_ids")?);
        }
    }
    Some(Onboarding {
        enabled: flag(root, "enabled")?,
        shown: channels.iter().any(|id| id == place),
        handed,
    })
}

impl Target {
    /// The requests that ask who may view the target's Discord channel, of
    /// the server `guild`, in the order
    /// [`read_viewers`](Self::read_viewers) takes their answers: the
    /// channel, with its overwrites; the server, with its owner and its
    /// roles; and the server's onboarding
    /// (<https://discord.com/developers/docs/resources/guild#get-guild-onboarding>).
    /// Each reads at most [`MOST_PAGE_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but a Discord bot;
    /// [`Kind::BadId`] where `guild` is not written as Discord writes a
    /// server's id.
    pub fn viewers(&self, guild: &str) -> Result<[Request; 3], Error> {
        let (base, place) = self.viewed(guild)?;
        let server = format!("{base}/guilds/{}", segment(self.vendor, guild)?);
        let onboarding = format!("{server}/onboarding");
        Ok([
            self.reading(format!("{base}/channels/{place}"), MOST_PAGE_BYTES),
            self.reading(server, MOST_PAGE_BYTES),
            self.reading(onboarding, MOST_PAGE_BYTES),
        ])
    }

    /// Who may view the target's Discord channel, of the server `guild`,
    /// from `answers`, those to the requests [`viewers`](Self::viewers)
    /// wrote, in their order.
    ///
    /// # Errors
    ///
    /// Those of [`viewers`](Self::viewers); [`Kind::BadId`] where the
    /// channel is not in the server `guild`; [`Kind::Unsupported`] where it
    /// is a thread, whose viewers are its parent channel's, which a target
    /// of the parent asks; a refusal where an answer is one, as
    /// [`read`](Self::read) says it; and [`Kind::Refused`] where an answer
    /// is longer than [`MOST_PAGE_BYTES`], is of another channel or server,
    /// or does not say all that is asked of it: who may view a channel is
    /// never told in part.
    pub fn read_viewers(&self, guild: &str, answers: [&Response; 3]) -> Result<Viewers, Error> {
        let (_, place) = self.viewed(guild)?;
        let [channel, server, onboarding] = answers;
        let vendor = self.vendor;
        let read = self.listing(channel, |root| {
            let own = text_at(root, "id") == Some(place);
            read_channel(root).filter(|_| own)
        })?;
        if read.guild.as_deref() != Some(guild) {
            return Err(Error::of(Kind::BadId, vendor));
        }
        if read.thread {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let (listed, roles) = self.listing(server, |root| read_guild_roles(root, guild))?;
        let onboarding = self.listing(onboarding, |root| read_onboarding(root, guild, place))?;
        let unsaid = |answer: &Response| {
            Error::of(Kind::Refused, vendor).answered(answer.status, None, None, None)
        };
        let members = let_in(&read).ok_or_else(|| unsaid(channel))?;
        // An owner left out would be a viewer nobody is told of.
        let owner = listed.owner.ok_or_else(|| unsaid(server))?;
        let server_roles = roles.clone();
        let (everyone, roles) = viewing(&read, guild, roles).ok_or_else(|| unsaid(server))?;
        Ok(Viewers {
            owner,
            everyone,
            roles,
            server_roles,
            members,
            onboarding,
        })
    }

    /// The base of a Discord bot's API and its channel, where the target is
    /// one and `guild` is written as a server's id.
    fn viewed(&self, guild: &str) -> Result<(&str, &str), Error> {
        let bot = self.discord_bot()?;
        if snowflake(guild) {
            Ok(bot)
        } else {
            Err(Error::of(Kind::BadId, self.vendor))
        }
    }
}

#[cfg(test)]
mod tests;
