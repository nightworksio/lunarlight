//! Where a Discord bot stands among a server's roles: what it holds across
//! the server, and which of the server's roles it may give and take.
//!
//! An application whose members opt into a role gives it to them, and
//! learns that it may not from the first member it fails. Discord lets a
//! bot give a role where it holds Manage Roles across the server and the
//! role stands below the bot's own highest
//! (<https://discord.com/developers/docs/topics/permissions#permission-hierarchy>),
//! so both are read before anyone asks.

use jiff::Timestamp;
use lunarlight_http::{Request, Response};
use lunarlight_json::Node;

use crate::act::segment;
use crate::commands::Role;
use crate::conversation::{Permission, Permissions, Server, across, read_member, read_server};
use crate::error::{Error, Kind};
use crate::history::{Account, MOST_PAGE_BYTES, list_at, text_at};
use crate::target::Target;

/// Where a Discord bot stands in a server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    guild: String,
    owner: bool,
    permissions: Permissions,
    highest: i64,
    roles: Vec<Role>,
}

impl Standing {
    /// Whether the bot owns the server.
    #[must_use]
    pub const fn owner(&self) -> bool {
        self.owner
    }

    /// What it holds across the server, before any channel's overwrites:
    /// every permission for the server's owner and an administrator, and
    /// no more than seeing a channel and reading its history while it is
    /// timed out.
    #[must_use]
    pub const fn permissions(&self) -> Permissions {
        self.permissions
    }

    /// Until when it is timed out, where a timeout holds it back at the time
    /// its standing was read for, as
    /// [`Permissions::timed_out`] says: a role it does not
    /// [`give`](Self::gives) may be one it gives once that is over.
    #[must_use]
    pub const fn timed_out(&self) -> Option<Timestamp> {
        self.permissions.timed_out()
    }

    /// The position of the highest role it holds, `@everyone`'s where it
    /// holds no other.
    #[must_use]
    pub const fn highest(&self) -> i64 {
        self.highest
    }

    /// Every role of the server, `@everyone` among them, in the order
    /// Discord lists them, as the server's answer described them: what a
    /// caller asks [`gives`](Self::gives) of, with no request more.
    ///
    /// They were read with the rest of the server's answer, of at most
    /// [`MOST_PAGE_BYTES`]: a server whose roles take more than that has no
    /// standing read, as [`Target::read_standing`] says, and never one with
    /// part of its roles.
    #[must_use]
    pub fn roles(&self) -> &[Role] {
        &self.roles
    }

    /// Whether it may give a member the role `role` of the server, and take
    /// it: it holds Manage Roles, and `role` stands below its own highest,
    /// or it owns the server. Two roles at one position are ordered by
    /// their ids, and one beside its highest is said not to be the bot's to
    /// give, as Discord says a lower position is.
    ///
    /// Nobody gives `@everyone`, which every member holds, or a role an
    /// integration [manages](Role::managed).
    #[must_use]
    pub fn gives(&self, role: &Role) -> bool {
        role.id() != self.guild
            && !role.managed()
            && (self.owner
                || self.permissions.holds(Permission::ManageRoles)
                    && role.position() < self.highest)
    }
}

/// The server the answer `root` describes and each of its roles, where it
/// is the one `guild` names.
pub(crate) fn read_guild_roles(root: &Node<'_>, guild: &str) -> Option<(Server, Vec<Role>)> {
    if text_at(root, "id") != Some(guild) {
        return None;
    }
    let roles = list_at(root, "roles")?
        .map(|role| Role::read(&role))
        .collect::<Option<_>>()?;
    Some((read_server(root)?, roles))
}

impl Target {
    /// The requests that ask where the Discord bot `account` stands in the
    /// server `guild`, in the order
    /// [`read_standing`](Self::read_standing) takes their answers: the
    /// server, with its owner and its roles, and the bot as its member,
    /// with the roles it holds. Each reads at most [`MOST_PAGE_BYTES`] of
    /// its answer.
    ///
    /// # Errors
    ///
    /// As [`permissions`](Self::permissions).
    pub fn standing(&self, account: &Account, guild: &str) -> Result<[Request; 2], Error> {
        let (base, bot) = self.serving(account, guild)?;
        let server = format!("{base}/guilds/{}", segment(self.vendor, guild)?);
        let member = format!("{server}/members/{}", segment(self.vendor, bot)?);
        Ok([
            self.reading(server, MOST_PAGE_BYTES),
            self.reading(member, MOST_PAGE_BYTES),
        ])
    }

    /// Where the Discord bot `account` stands in the server `guild` at
    /// `now`, from `answers`, those to the requests
    /// [`standing`](Self::standing) wrote, in their order.
    ///
    /// # Errors
    ///
    /// As [`permissions`](Self::permissions); a refusal where an answer is
    /// one, as [`read`](Self::read) says it; and [`Kind::Refused`] where an
    /// answer is longer than [`MOST_PAGE_BYTES`], is of another server, or
    /// does not say what is asked of it: each role as Discord describes
    /// one, the server's `@everyone` among them, or a timeout that is not a
    /// time.
    pub fn read_standing(
        &self,
        account: &Account,
        guild: &str,
        answers: [&Response; 2],
        now: Timestamp,
    ) -> Result<Standing, Error> {
        let (_, bot) = self.serving(account, guild)?;
        let [server, member] = answers;
        let (listed, roles) = self.listing(server, |root| read_guild_roles(root, guild))?;
        let member = self.listing(member, read_member)?;
        let held =
            |role: &&Role| role.id() == guild || member.held.iter().any(|id| id == role.id());
        let highest = roles.iter().filter(held).map(Role::position).max();
        across(bot, &member, guild, &listed, now)
            .zip(highest)
            .map(|(permissions, highest)| Standing {
                guild: guild.to_owned(),
                owner: listed.owner.as_deref() == Some(bot),
                permissions,
                highest,
                roles,
            })
            .ok_or_else(|| {
                Error::of(Kind::Refused, self.vendor).answered(server.status, None, None, None)
            })
    }
}

#[cfg(test)]
mod tests;
