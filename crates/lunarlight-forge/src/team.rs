//! An owner's teams, and the members of each.
//!
//! GitHub's and Forgejo's organizations hold teams; GitLab has none, and a
//! group stands in for one, so a group's teams are the group itself and
//! every group below it, each named by its full path, as a CODEOWNERS file
//! names it.

use lunarlight_http::{Flow, Method, Request, Response, Step, status};
use serde::Deserialize;

use crate::account::{Account, HubUser, LabUser};
use crate::answer::{checked, json, number};
use crate::api::{Forge, sized};
use crate::error::{Error, Kind};
use crate::list::{List, Listed};
use crate::owner::{Owner, OwnerKind, group_segment};
use crate::repository::{numbered, segment};

/// A team of an organization, or on GitLab a group.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Team {
    id: Option<u64>,
    name: String,
    slug: String,
}

impl Team {
    /// The team `slug` names, of id `id` where the forge names one, as a
    /// caller holds one it read before: its members are listed by its id
    /// on Forgejo, by its slug on GitHub, and on GitLab by its id, or its
    /// full path where it has none.
    #[must_use]
    pub fn new(id: Option<u64>, name: &str, slug: &str) -> Self {
        Self {
            id,
            name: name.to_owned(),
            slug: slug.to_owned(),
        }
    }

    /// Its id, where the forge names one.
    #[must_use]
    pub const fn id(&self) -> Option<u64> {
        self.id
    }

    /// Its name, as the forge shows it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What a review request or a CODEOWNERS file names it by after its
    /// owner: GitHub's slug, Forgejo's name, and a GitLab group's full
    /// path.
    #[must_use]
    pub fn slug(&self) -> &str {
        &self.slug
    }
}

/// Which members of a team are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Membership {
    /// Its own members: on GitLab a group's direct members. GitHub lists
    /// the members of the teams below a team among its own.
    Direct,
    /// Its own members and those it holds through another: on GitLab a
    /// group's members and those of the groups above it, which hold the
    /// same access to it. GitHub and Forgejo list the same as
    /// [`Direct`](Self::Direct).
    Inherited,
}

impl Membership {
    /// Every kind, in this order.
    pub const ALL: [Self; 2] = [Self::Direct, Self::Inherited];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Inherited => "inherited",
        }
    }
}

/// A team, as GitHub and Forgejo write one, or GitLab a group.
#[derive(Deserialize)]
struct Written {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    slug: Option<String>,
    full_path: Option<String>,
}

impl Written {
    /// The team it is on `forge`.
    ///
    /// # Errors
    ///
    /// [`Kind::Malformed`] where GitHub names no slug, or GitLab no full
    /// path.
    fn read(self, forge: Forge) -> Result<Team, Error> {
        let slug = match forge {
            Forge::GitHub => self.slug,
            Forge::GitLab => self.full_path,
            Forge::Forgejo => Some(self.name.clone()),
        };
        Ok(Team {
            id: Some(self.id),
            name: self.name,
            slug: slug.ok_or_else(|| Error::new(Kind::Malformed))?,
        })
    }
}

/// The teams one page of `forge`'s lists, and how many.
fn teams(forge: Forge, body: &[u8]) -> Result<(Vec<Team>, usize), Error> {
    let read = json::<Vec<Written>>(body)?
        .into_iter()
        .map(|team| team.read(forge))
        .collect::<Result<Vec<_>, _>>()?;
    let listed = read.len();
    Ok((read, listed))
}

/// The members one page of `forge`'s lists, and how many.
fn members(forge: Forge, body: &[u8]) -> Result<(Vec<Account>, usize), Error> {
    let read: Vec<Account> = match forge {
        Forge::GitLab => json::<Vec<LabUser>>(body)?
            .into_iter()
            .map(Account::from)
            .collect(),
        Forge::GitHub | Forge::Forgejo => json::<Vec<HubUser>>(body)?
            .into_iter()
            .map(Account::from)
            .collect(),
    };
    let listed = read.len();
    Ok((read, listed))
}

/// The flow that lists an owner's teams: the listing of its teams, after
/// the group itself on GitLab.
///
/// Its output is a listing's: every team, or nothing where there is no
/// such owner, or the token may not see its teams.
#[derive(Debug)]
pub struct Teaming {
    group: Option<Request>,
    found: Option<Team>,
    list: List<Team>,
    most: usize,
}

impl Flow for Teaming {
    type Output = Option<Listed<Team>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.found = None;
        match &self.group {
            Some(group) => group.clone(),
            None => self.list.start(),
        }
    }

    /// # Errors
    ///
    /// As [`List`] says, and where GitLab refuses the group, or answers
    /// what is too long or no group.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if self.group.is_some() && self.found.is_none() {
            if response.status == status::NOT_FOUND {
                return Ok(Step::Done(None));
            }
            let group = json::<Written>(checked(Forge::GitLab, &response)?)?;
            self.found = Some(group.read(Forge::GitLab)?);
            return Ok(Step::Send(self.list.start()));
        }
        Ok(match self.list.answer(response)? {
            Step::Send(next) => Step::Send(next),
            Step::Done(None) => Step::Done(None),
            Step::Done(Some(listed)) => {
                let whole = listed.whole();
                let mut items: Vec<Team> = self.found.take().into_iter().collect();
                items.extend(listed.into_items());
                let most = self.most;
                let whole = whole && items.len() <= most;
                items.truncate(most);
                Step::Done(Some(Listed::new(items, whole)))
            }
        })
    }
}

impl Owner {
    /// The flow that lists its teams: an organization's on GitHub and
    /// Forgejo, and on GitLab the group itself, first, and then every group
    /// below it, however deep.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a user, who holds no teams.
    pub fn teams(&self) -> Result<Teaming, Error> {
        if self.kind() != OwnerKind::Organization {
            return Err(Error::new(Kind::Unsupported));
        }
        let forge = self.forge();
        let (group, tail) = match forge {
            Forge::GitLab => (
                Some(self.api().request(Method::Get, self.url().to_owned())),
                "descendant_groups",
            ),
            Forge::GitHub | Forge::Forgejo => (None, "teams"),
        };
        let first = format!(
            "{}/{tail}?{}={}",
            self.url(),
            sized(forge),
            self.page_size()
        );
        Ok(Teaming {
            group,
            found: None,
            list: List::of(self.api(), first, teams),
            most: self.api().read_within().most_items(),
        })
    }

    /// The flow that lists the members of its team `team`, as
    /// `membership` says, each by the account the forge names: GitHub's
    /// by the team's slug, Forgejo's by its id, and a GitLab group's by
    /// its id, or its full path where it names none.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a user; and [`Kind::BadName`] where the
    /// team names no slug, no id on Forgejo, or one that is not read.
    pub fn team_members(
        &self,
        team: &Team,
        membership: Membership,
    ) -> Result<List<Account>, Error> {
        if self.kind() != OwnerKind::Organization {
            return Err(Error::new(Kind::Unsupported));
        }
        let forge = self.forge();
        let base = self.api().base();
        let below = match (forge, team.id) {
            (Forge::GitHub, _) => format!("{}/teams/{}/members", self.url(), segment(&team.slug)?),
            (Forge::Forgejo, Some(id)) => format!("{base}/teams/{}/members", numbered(id)?),
            (Forge::Forgejo, None) => return Err(Error::new(Kind::BadName)),
            (Forge::GitLab, id) => {
                let group = match id {
                    Some(id) => numbered(id)?.to_string(),
                    None => group_segment(&team.slug)?,
                };
                let all = match membership {
                    Membership::Direct => "",
                    Membership::Inherited => "/all",
                };
                format!("{base}/groups/{group}/members{all}")
            }
        };
        let first = format!("{below}?{}={}", sized(forge), self.page_size());
        Ok(List::of(self.api(), first, members))
    }
}

#[cfg(test)]
mod tests;
