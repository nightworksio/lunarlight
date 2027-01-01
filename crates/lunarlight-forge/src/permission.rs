//! The access an account has to a repository, read into one level.
//!
//! GitHub names five roles, which a person holds directly, through a team
//! or as an organization's owner; Forgejo names fewer, its owner and
//! administrator each the most; and GitLab writes a number, an access
//! level, which a member holds on the project or on a group above it. Each
//! is read into one [`AccessLevel`], the forge's own word kept beside it.
//!
//! What a GitLab token itself may do is its scopes, which
//! [`Api::token_self`] reads with the day it expires.

use jiff::civil::Date;
use lunarlight_http::Method;
use serde::Deserialize;

use crate::answer::{Counted, json, number};
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
use crate::milestone::day;
use crate::owner::login_segment;
use crate::repository::{Repository, numbered, queried};
use crate::single::Get;

/// How much an account may do on a repository, the least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum AccessLevel {
    /// Nothing past what anyone may: no role, or one the forge names below
    /// reading, as GitLab's minimal access.
    None,
    /// Read its code and take part in its issues.
    Read,
    /// Also sort its issues and pull requests, as GitHub's triage role
    /// and GitLab's Reporter may.
    Triage,
    /// Also push to it, as GitHub's write role and GitLab's Developer
    /// may.
    Write,
    /// Also manage it short of what is most sensitive, as GitHub's
    /// maintain role and GitLab's Maintainer may.
    Maintain,
    /// Everything, as GitHub's admin role, Forgejo's owner and
    /// administrator and GitLab's Owner may.
    Admin,
}

impl AccessLevel {
    /// Every level, the least first.
    pub const ALL: [Self; 6] = [
        Self::None,
        Self::Read,
        Self::Triage,
        Self::Write,
        Self::Maintain,
        Self::Admin,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Read => "read",
            Self::Triage => "triage",
            Self::Write => "write",
            Self::Maintain => "maintain",
            Self::Admin => "admin",
        }
    }

    /// The level GitLab's access level `level` is: the highest whose least
    /// number in [`GITLAB_ACCESS_LEVELS`] it reaches, and none below them
    /// all.
    #[must_use]
    pub fn of_gitlab(level: u64) -> Self {
        GITLAB_ACCESS_LEVELS
            .iter()
            .rev()
            .find(|(_, least)| level >= *least)
            .map_or(Self::None, |(held, _)| *held)
    }

    /// The level a GitHub or Forgejo role named `said` is, in any ASCII
    /// case: GitHub's `admin`, `maintain`, `write`, `triage` and `read`,
    /// GitHub's older `push` and `pull`, and Forgejo's `owner`, `admin`,
    /// `write` and `read`. Any other name, such as a custom role's, is
    /// none, so a role a forge adds is never read as more than it is.
    fn named(said: &str) -> Self {
        let is = |name: &str| said.eq_ignore_ascii_case(name);
        if is("admin") || is("owner") {
            Self::Admin
        } else if is("maintain") {
            Self::Maintain
        } else if is("write") || is("push") {
            Self::Write
        } else if is("triage") {
            Self::Triage
        } else if is("read") || is("pull") {
            Self::Read
        } else {
            Self::None
        }
    }
}

/// The least of GitLab's access levels each [`AccessLevel`] is, as GitLab
/// numbers its roles: Guest and Planner read, Reporter triages, Developer
/// writes, Maintainer maintains and Owner administers. Minimal access, 5,
/// is below them all.
pub const GITLAB_ACCESS_LEVELS: [(AccessLevel, u64); 5] = [
    (AccessLevel::Read, 10),
    (AccessLevel::Triage, 20),
    (AccessLevel::Write, 30),
    (AccessLevel::Maintain, 40),
    (AccessLevel::Admin, 50),
];

/// The access an account has to a repository: its level, and what the
/// forge said of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permission {
    level: AccessLevel,
    said: String,
}

impl Permission {
    /// Its level.
    #[must_use]
    pub const fn level(&self) -> AccessLevel {
        self.level
    }

    /// What the forge said of it: GitHub's role, by its name, a custom
    /// role's too; Forgejo's permission; and GitLab's access level, written
    /// in decimal.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }
}

/// What GitHub and Forgejo say each of a repository's actions is allowed,
/// GitHub's five and Forgejo's three, or GitLab the access levels an
/// account holds on a project and on its group; each left out where the
/// forge says nothing of it.
#[derive(Deserialize, Default)]
struct Allowed {
    admin: Option<bool>,
    maintain: Option<bool>,
    push: Option<bool>,
    triage: Option<bool>,
    pull: Option<bool>,
    project_access: Option<LabMember>,
    group_access: Option<LabMember>,
}

impl Allowed {
    /// The most GitHub or Forgejo says it allows.
    fn level(&self) -> AccessLevel {
        [
            (self.admin, AccessLevel::Admin),
            (self.maintain, AccessLevel::Maintain),
            (self.push, AccessLevel::Write),
            (self.triage, AccessLevel::Triage),
            (self.pull, AccessLevel::Read),
        ]
        .into_iter()
        .find(|(allowed, _)| *allowed == Some(true))
        .map_or(AccessLevel::None, |(_, level)| level)
    }

    /// The higher of the levels GitLab says its account holds.
    fn gitlab(self) -> AccessLevel {
        [self.project_access, self.group_access]
            .into_iter()
            .flatten()
            .map(|member| AccessLevel::of_gitlab(member.access_level))
            .max()
            .unwrap_or(AccessLevel::None)
    }
}

/// A collaborator's permission, as GitHub and Forgejo answer it.
#[derive(Deserialize)]
struct HubCollaborator {
    permission: Option<String>,
    role_name: Option<String>,
    user: Option<HubPermitted>,
}

/// The account a collaborator's permission is of, with what it is
/// allowed, as GitHub names it.
#[derive(Deserialize)]
struct HubPermitted {
    permissions: Option<Allowed>,
}

/// A member's access, as GitLab answers it.
#[derive(Deserialize)]
struct LabMember {
    #[serde(deserialize_with = "number")]
    access_level: u64,
}

/// The permission `body` holds, as `forge` writes it: GitHub's by what
/// its account is allowed where it says, else by the role it names, and
/// Forgejo's by the permission it names.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not one, or names no role.
fn permission(forge: Forge, body: &[u8]) -> Result<Option<Permission>, Error> {
    if forge == Forge::GitLab {
        let member: LabMember = json(body)?;
        return Ok(Some(Permission {
            level: AccessLevel::of_gitlab(member.access_level),
            said: member.access_level.to_string(),
        }));
    }
    let read: HubCollaborator = json(body)?;
    let said = read
        .role_name
        .or(read.permission)
        .ok_or_else(|| Error::new(Kind::Malformed))?;
    let allowed = read.user.and_then(|user| user.permissions);
    let level = match (forge, allowed) {
        (Forge::GitHub, Some(allowed)) => allowed.level(),
        _ => AccessLevel::named(&said),
    };
    Ok(Some(Permission { level, said }))
}

/// What a repository says its token is allowed, as each forge writes it.
#[derive(Deserialize)]
struct Permitted {
    permissions: Option<Allowed>,
}

/// The level of access `body`, a repository as `forge` describes it, says
/// its token has: none where it says nothing of it.
fn accessed(forge: Forge, body: &[u8]) -> Result<Option<AccessLevel>, Error> {
    let allowed = json::<Permitted>(body)?.permissions.unwrap_or_default();
    Ok(Some(match forge {
        Forge::GitLab => allowed.gitlab(),
        Forge::GitHub | Forge::Forgejo => allowed.level(),
    }))
}

/// An account, as GitHub and Forgejo answer one, or GitLab lists one.
#[derive(Deserialize)]
struct Numbered {
    #[serde(deserialize_with = "number")]
    id: u64,
}

/// The id of the account `body` holds: on GitLab the first it lists,
/// none where it lists none.
fn user_id(forge: Forge, body: &[u8]) -> Result<Option<u64>, Error> {
    Ok(match forge {
        Forge::GitLab => json::<Vec<Numbered>>(body)?
            .first()
            .map(|account| account.id),
        Forge::GitHub | Forge::Forgejo => Some(json::<Numbered>(body)?.id),
    })
}

/// One granular scope of a GitLab token: some permissions, and what they
/// reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GranularScope {
    access: String,
    permissions: Vec<String>,
    project: Option<u64>,
    group: Option<u64>,
}

impl GranularScope {
    /// What its permissions reach, as GitLab names it: `personal_projects`,
    /// `all_memberships`, `selected_memberships`, `user` or `instance`.
    #[must_use]
    pub fn access(&self) -> &str {
        &self.access
    }

    /// Its permissions, as GitLab names them, such as `read_job`.
    #[must_use]
    pub fn permissions(&self) -> &[String] {
        &self.permissions
    }

    /// The project it is for, where it is for one.
    #[must_use]
    pub const fn project(&self) -> Option<u64> {
        self.project
    }

    /// The group it is for, where it is for one.
    #[must_use]
    pub const fn group(&self) -> Option<u64> {
        self.group
    }
}

/// A GitLab token, as it reads itself: its name, whose it is, whether it is
/// active, the scopes it was given, and the day it expires, where it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenInfo {
    name: String,
    user: Option<u64>,
    active: Option<bool>,
    scopes: Vec<String>,
    granular: Vec<GranularScope>,
    expires: Option<Date>,
}

impl TokenInfo {
    /// The name it was given when it was made.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The id of the account it acts as, where GitLab says: a person's, or
    /// the bot's of a project or a group access token, whose access
    /// [`Repository::member_access`] reads.
    #[must_use]
    pub const fn user_id(&self) -> Option<u64> {
        self.user
    }

    /// Whether it is active, neither revoked nor expired, where GitLab
    /// says. A token GitLab does not say it of is not known to be.
    #[must_use]
    pub const fn active(&self) -> Option<bool> {
        self.active
    }

    /// The scopes it was given, as GitLab names them: `api`, `read_api`
    /// and the others. A token given granular scopes may do what those
    /// say, which [`granular_scopes`](Self::granular_scopes) reads.
    #[must_use]
    pub fn scopes(&self) -> &[String] {
        &self.scopes
    }

    /// The granular scopes it was given, where it was given some in place
    /// of [`scopes`](Self::scopes). A GitLab before 19.5 does not name them
    /// to the token itself, so there an empty list says nothing.
    #[must_use]
    pub fn granular_scopes(&self) -> &[GranularScope] {
        &self.granular
    }

    /// The day it expires, where it does: GitLab ends it at the start of
    /// that day, in UTC.
    #[must_use]
    pub const fn expires(&self) -> Option<Date> {
        self.expires
    }
}

/// A granular scope, as GitLab writes one of a token's.
#[derive(Deserialize)]
struct LabGranular {
    access: String,
    permissions: Vec<String>,
    project_id: Option<Counted>,
    group_id: Option<Counted>,
}

/// A token, as GitLab writes one.
#[derive(Deserialize)]
struct LabToken {
    name: String,
    user_id: Option<Counted>,
    active: Option<bool>,
    scopes: Vec<String>,
    granular_scopes: Option<Vec<LabGranular>>,
    expires_at: Option<String>,
}

/// The token `body` holds, found.
fn token(_: Forge, body: &[u8]) -> Result<Option<TokenInfo>, Error> {
    itself(body).map(Some)
}

/// The token `body` holds.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is no token, or the day it expires is not
/// one.
fn itself(body: &[u8]) -> Result<TokenInfo, Error> {
    let read: LabToken = json(body)?;
    let expires = read.expires_at.as_deref().map(day).transpose()?;
    Ok(TokenInfo {
        name: read.name,
        user: read.user_id.map(|Counted(id)| id),
        active: read.active,
        scopes: read.scopes,
        granular: read
            .granular_scopes
            .unwrap_or_default()
            .into_iter()
            .map(|scope| GranularScope {
                access: scope.access,
                permissions: scope.permissions,
                project: scope.project_id.map(|Counted(id)| id),
                group: scope.group_id.map(|Counted(id)| id),
            })
            .collect(),
        expires,
    })
}

/// The scopes of the GitLab token `body` holds, where they say what it may
/// do: nothing of one with granular scopes, which are permissions, nor of one
/// that names none, as GitLab gives a token one or the other and an older
/// one does not name the granular ones to the token itself.
pub(crate) fn token_scopes(body: &[u8]) -> Result<Option<Vec<String>>, Error> {
    let read = itself(body)?;
    Ok(Some(read.scopes).filter(|scopes| read.granular.is_empty() && !scopes.is_empty()))
}

impl Repository {
    /// The flow that reads the access its own token has to it, as the
    /// forge describes the repository to that token: GitHub's and
    /// Forgejo's by what they say the token is allowed, and GitLab's by the
    /// higher of the access levels its account holds on the project and
    /// on its group. Nothing where the repository is not there, or the
    /// token may not see it.
    #[must_use]
    pub fn own_access(&self) -> Get<AccessLevel> {
        Get::new(self.forge(), self.get(""), accessed)
    }

    /// The flow that reads the permission the account `login` has on it,
    /// directly, through a team or as its owner's: it, or nothing where
    /// there is no such account.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab, which reads a member by its id, as
    /// [`member_access`](Self::member_access) asks; and [`Kind::BadName`]
    /// where `login` is empty, `.` or `..`, longer than is read, or holds a
    /// character no login of the forge has, as [`Api::user`] says.
    pub fn permission(&self, login: &str) -> Result<Get<Permission>, Error> {
        if self.forge() == Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        let tail = format!(
            "/collaborators/{}/permission",
            login_segment(self.forge(), login)?
        );
        Ok(Get::new(self.forge(), self.get(&tail), permission))
    }

    /// The flow that reads the access GitLab's account `id` has to it, as
    /// a member of the project or of a group above it, its highest: it,
    /// or nothing where the account is no member.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and Forgejo, which read a person by
    /// login, as [`permission`](Self::permission) asks; and
    /// [`Kind::BadName`] where `id` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn member_access(&self, id: u64) -> Result<Get<Permission>, Error> {
        if self.forge() != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        let tail = format!("/members/all/{}", numbered(id)?);
        Ok(Get::new(self.forge(), self.get(&tail), permission))
    }
}

impl Api {
    /// The flow that reads the id of the account `login`, which GitLab
    /// names a member by: GitLab's user of that username, which it matches
    /// without regard to case, and GitHub's and Forgejo's user or
    /// organization of that login. Nothing where there is none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `login` is empty, `.` or `..`, longer than
    /// is read, or holds a character no login of the forge has, as
    /// [`user`](Self::user) says.
    pub fn user_id(&self, login: &str) -> Result<Get<u64>, Error> {
        let named = login_segment(self.forge(), login)?;
        let url = match self.forge() {
            Forge::GitLab => format!("{}/users?username={}", self.base(), queried(login)?),
            Forge::GitHub | Forge::Forgejo => format!("{}/users/{named}", self.base()),
        };
        Ok(Get::new(
            self.forge(),
            self.request(Method::Get, url),
            user_id,
        ))
    }

    /// The flow that reads the GitLab token it asks with: its name, whose
    /// it is, whether it is active, its scopes and the day it expires.
    /// Nothing where the token is not a personal, group or project access
    /// token, which GitLab answers with `404`.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and Forgejo, which read no token
    /// this way.
    pub fn token_self(&self) -> Result<Get<TokenInfo>, Error> {
        if self.forge() != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        let url = format!("{}/personal_access_tokens/self", self.base());
        Ok(Get::new(
            Forge::GitLab,
            self.request(Method::Get, url),
            token,
        ))
    }
}

#[cfg(test)]
mod tests;
