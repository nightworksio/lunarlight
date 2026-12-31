//! Whose account a token is, by its login alone: what a write that names
//! its account, or a check of whom a CI job acts as, asks for without the
//! account's addresses.
//!
//! [`Api::identity`] asks GitHub and Forgejo for the account's addresses
//! as well, which needs a scope a token for writing seldom has and which a
//! job's token never has. So [`Api::login`] asks one request alone: the
//! account the token is, at `/user`. GitLab answers `/user` to no job
//! token, and answers a job token's own job at `/job`, with the account
//! whose job it is
//! (<https://docs.gitlab.com/api/jobs/#retrieve-job-with-a-job-token>), so
//! a GitLab job token is asked there.

use lunarlight_http::{Flow, Method, Request, Response, Step};
use serde::Deserialize;

use crate::answer::{checked, filled, json, number};
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
use crate::identity::{ForgejoSelf, HubSelf, MOST_DISPLAY_NAME, MOST_LOGIN};

/// The account a token is, by its number, its login and the name it shows,
/// and none of its addresses.
///
/// Its login and its name are as the forge wrote them, texts their holder
/// chose, so a caller shows them as a stranger's.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Login {
    id: u64,
    handle: String,
    name: Option<String>,
}

impl Login {
    /// The forge's number of the account, which stays the same where the
    /// login is renamed.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its login, as the forge writes it: GitHub's and Forgejo's `login`,
    /// GitLab's `username`.
    #[must_use]
    pub fn login(&self) -> &str {
        &self.handle
    }

    /// The name it shows, where it gave one: GitHub's and GitLab's `name`,
    /// Forgejo's `full_name`.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

/// A job, as GitLab answers a job token's own, by the account whose job it
/// is.
#[derive(Deserialize)]
struct LabJob {
    user: LabUser,
}

/// An account, as GitLab answers the token's own or names whose job it is;
/// its address is not read.
#[derive(Deserialize)]
struct LabUser {
    #[serde(deserialize_with = "number")]
    id: u64,
    username: String,
    #[serde(default, deserialize_with = "filled")]
    name: Option<String>,
}

/// The flow that reads whose account its token is, by its login: one
/// request.
///
/// Its `Debug` shows no token.
#[derive(Debug)]
pub struct ReadingLogin {
    forge: Forge,
    job: bool,
    request: Request,
}

impl Flow for ReadingLogin {
    type Output = Login;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// As the forge refuses the request: [`Kind::Unauthorized`] a token it
    /// does not take, and [`Kind::Forbidden`] one that may not read its
    /// account, as GitHub answers an installation's token. [`Kind::Malformed`]
    /// where the answer is not the account, or the job, it should be, or
    /// its number is not a whole number of none or more; and
    /// [`Kind::TooLong`] where the answer, the login or the name is longer
    /// than is read.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let body = checked(self.forge, &response)?;
        let (id, login, name) = match (self.forge, self.job) {
            (Forge::GitLab, true) => {
                let read: LabJob = json(body)?;
                (read.user.id, read.user.username, read.user.name)
            }
            (Forge::GitLab, false) => {
                let read: LabUser = json(body)?;
                (read.id, read.username, read.name)
            }
            (Forge::GitHub, _) => {
                let read: HubSelf = json(body)?;
                (read.id, read.login, read.name)
            }
            (Forge::Forgejo, _) => {
                let read: ForgejoSelf = json(body)?;
                (read.id, read.login, read.full_name)
            }
        };
        let named_long = name
            .as_ref()
            .is_some_and(|name| name.len() > MOST_DISPLAY_NAME);
        if login.len() > MOST_LOGIN || named_long {
            return Err(Error::new(Kind::TooLong));
        }
        Ok(Step::Done(Login {
            id,
            handle: login,
            name,
        }))
    }
}

impl Api {
    /// The flow that reads whose account the token it asks with is, by its
    /// number, its login and the name it shows, in one request and without
    /// the account's addresses: the account at `/user`, or on GitLab with a
    /// job token the job at `/job`, whose account it is.
    ///
    /// It needs a token that may read its own account: on GitHub one with
    /// `read:user`, or none for a fine-grained token; GitHub answers an app
    /// installation's token, which a job's `GITHUB_TOKEN` is, as
    /// [`Kind::Forbidden`], as it is no account's. On GitLab an access
    /// token with `read_user`, or a job token; and on Forgejo one with
    /// `read:user`.
    #[must_use]
    pub fn login(&self) -> ReadingLogin {
        let base = self.base();
        let job = self.forge() == Forge::GitLab && self.job_token();
        let tail = if job { "job" } else { "user" };
        ReadingLogin {
            forge: self.forge(),
            job,
            request: self.request(Method::Get, format!("{base}/{tail}")),
        }
    }
}

#[cfg(test)]
mod tests;
