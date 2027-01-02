//! An account by its login, its number and the name it shows: the one a
//! token is, as a write that names its account, or a check of whom a CI job
//! acts as, asks for without the account's addresses; or any other, asked
//! for by its login or its number.
//!
//! [`Api::identity`] asks GitHub and Forgejo for the account's addresses
//! as well, which needs a scope a token for writing seldom has and which a
//! job's token never has. So [`Api::login`] asks one request alone: the
//! account the token is, at `/user`. GitLab answers `/user` to no job
//! token, and answers a job token's own job at `/job`, with the account
//! whose job it is
//! (<https://docs.gitlab.com/api/jobs/#retrieve-job-with-a-job-token>), so
//! a GitLab job token is asked there.
//!
//! GitHub answers `/user` to no app installation's token, which a job's
//! `GITHUB_TOKEN` is, but with `403`. Its GraphQL API answers such a token
//! the account it acts as, at `viewer`. So a token refused so is asked for
//! there once, and any other costs the one request. GitHub's documentation
//! does not say that it does: it is what it answered a job's token on the
//! first of January 2027, `github-actions[bot]`.
//!
//! Any other account is read where each forge tells one: GitHub's at
//! `/users/{username}` and `/user/{account_id}`
//! (<https://docs.github.com/en/rest/users/users>), GitLab's at
//! `/users?username=` and `/users/:id`
//! (<https://docs.gitlab.com/api/users/>), and Forgejo's at
//! `/users/{username}` and, by its number, `/users/search?uid=`, which its
//! API description names (<https://codeberg.org/api/swagger>).

use lunarlight_http::{Flow, Method, Request, Response, Step, status};
use serde::Deserialize;
use serde_json::json;

use crate::answer::{self, checked, filled, number};
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
use crate::graphql::{self, data};
use crate::identity::{ForgejoSelf, HubSelf, MOST_DISPLAY_NAME, MOST_LOGIN};
use crate::owner::login_segment;
use crate::repository::{numbered, queried};

/// An account, the one a token is or one asked for, by its number, its login
/// and the name it shows, and none of its addresses.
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

impl Login {
    /// The account numbered `id`, of the login `handle` and the name `name`.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLong`] where the login or the name is longer than is read.
    fn of(id: u64, handle: String, name: Option<String>) -> Result<Self, Error> {
        let named_long = name
            .as_ref()
            .is_some_and(|name| name.len() > MOST_DISPLAY_NAME);
        if handle.len() > MOST_LOGIN || named_long {
            return Err(Error::new(Kind::TooLong));
        }
        Ok(Self { id, handle, name })
    }
}

impl TryFrom<HubSelf> for Login {
    type Error = Error;

    fn try_from(read: HubSelf) -> Result<Self, Error> {
        Self::of(read.id, read.login, read.name)
    }
}

impl TryFrom<ForgejoSelf> for Login {
    type Error = Error;

    fn try_from(read: ForgejoSelf) -> Result<Self, Error> {
        Self::of(read.id, read.login, read.full_name)
    }
}

impl TryFrom<LabUser> for Login {
    type Error = Error;

    fn try_from(read: LabUser) -> Result<Self, Error> {
        Self::of(read.id, read.username, read.name)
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

/// What GitHub's GraphQL API is asked for the account a token acts as.
const VIEWER: &str = "{ viewer { login databaseId } }";

/// The account a token acts as, as GitHub's GraphQL API answers it.
#[derive(Deserialize)]
struct Viewed {
    viewer: Viewer,
}

/// An account, as GitHub's GraphQL API names one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Viewer {
    login: String,
    #[serde(deserialize_with = "number")]
    database_id: u64,
}

/// The flow that reads whose account its token is, by its login: one
/// request, and on GitHub a second for an app installation's token.
///
/// Its `Debug` shows no token.
#[derive(Debug)]
pub struct ReadingLogin {
    forge: Forge,
    job: bool,
    request: Request,
    /// What is asked where GitHub refuses the token as no account's.
    viewer: Option<Request>,
    /// That refusal, once it was made.
    refused: Option<Error>,
}

impl ReadingLogin {
    /// The account GitHub's GraphQL API answered that the token acts as.
    ///
    /// # Errors
    ///
    /// The first refusal, `refused`, where that API refuses the token too,
    /// and as the answer is refused otherwise.
    fn viewed(&self, response: &Response, refused: Error) -> Result<Login, Error> {
        match data::<Viewed>(self.forge, response) {
            Ok(Some(Viewed { viewer })) => Login::of(viewer.database_id, viewer.login, None),
            Ok(None) => Err(refused),
            Err(error) if matches!(error.reason(), Kind::Declined | Kind::Forbidden) => {
                Err(refused)
            }
            Err(error) => Err(error),
        }
    }
}

impl Flow for ReadingLogin {
    type Output = Login;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.refused = None;
        self.request.clone()
    }

    /// # Errors
    ///
    /// As the forge refuses the request: [`Kind::Unauthorized`] a token it
    /// does not take, and [`Kind::Forbidden`] one that may not read its
    /// account, on GitHub by either API. [`Kind::Malformed`]
    /// where the answer is not the account, or the job, it should be, or
    /// its number is not a whole number of none or more; and
    /// [`Kind::TooLong`] where the answer, the login or the name is longer
    /// than is read.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if let Some(refused) = self.refused.take() {
            return self.viewed(&response, refused).map(Step::Done);
        }
        let body = match (checked(self.forge, &response), &self.viewer) {
            (Err(refused), Some(viewer)) if refused.reason() == Kind::Forbidden => {
                let request = viewer.clone();
                self.refused = Some(refused);
                return Ok(Step::Send(request));
            }
            (body, _) => body?,
        };
        let login = match (self.forge, self.job) {
            (Forge::GitLab, true) => Login::try_from(answer::json::<LabJob>(body)?.user),
            (Forge::GitLab, false) => Login::try_from(answer::json::<LabUser>(body)?),
            (Forge::GitHub, _) => Login::try_from(answer::json::<HubSelf>(body)?),
            (Forge::Forgejo, _) => Login::try_from(answer::json::<ForgejoSelf>(body)?),
        };
        login.map(Step::Done)
    }
}

/// Which account is asked for.
#[derive(Debug)]
enum Asked {
    /// The one of this login.
    Login(String),
    /// The one of this number.
    Id(u64),
}

impl Asked {
    /// Whether `found` is the account asked for. Every forge takes a login
    /// for the same in either case, and a login is ASCII.
    fn is(&self, found: &Login) -> bool {
        match self {
            Self::Login(login) => found.login().eq_ignore_ascii_case(login),
            Self::Id(id) => found.id() == *id,
        }
    }
}

/// What Forgejo's search of its accounts answers.
#[derive(Deserialize)]
struct Searched {
    data: Vec<ForgejoSelf>,
}

/// The flow that reads an account by its login or its number: it, or
/// nothing where the forge has none, or shows none to the token.
///
/// Its `Debug` shows no token.
#[derive(Debug)]
pub struct ReadingAccount {
    forge: Forge,
    asked: Asked,
    request: Request,
}

impl ReadingAccount {
    /// The account asked for among those `listed`, as GitLab and Forgejo
    /// answer a search: never another, as a search that is not taken as it
    /// was asked lists everybody.
    fn among<T>(&self, listed: Vec<T>) -> Result<Option<Login>, Error>
    where
        Login: TryFrom<T, Error = Error>,
    {
        let read: Vec<Login> = listed
            .into_iter()
            .map(Login::try_from)
            .collect::<Result<_, _>>()?;
        Ok(read.into_iter().find(|found| self.asked.is(found)))
    }
}

impl Flow for ReadingAccount {
    type Output = Option<Login>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// As the forge refuses the request; [`Kind::Malformed`] where the
    /// answer is no account or no list of them; and [`Kind::TooLong`] where
    /// the answer, a login or a name is longer than is read.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        let body = checked(self.forge, &response)?;
        let found = match (self.forge, &self.asked) {
            (Forge::GitHub, _) => Some(Login::try_from(answer::json::<HubSelf>(body)?)?),
            (Forge::GitLab, Asked::Login(_)) => self.among(answer::json::<Vec<LabUser>>(body)?)?,
            (Forge::GitLab, Asked::Id(_)) => Some(Login::try_from(answer::json::<LabUser>(body)?)?),
            (Forge::Forgejo, Asked::Login(_)) => {
                Some(Login::try_from(answer::json::<ForgejoSelf>(body)?)?)
            }
            (Forge::Forgejo, Asked::Id(_)) => self.among(answer::json::<Searched>(body)?.data)?,
        };
        Ok(Step::Done(found))
    }
}

impl Api {
    /// The flow that reads the account of the login `login`, in either
    /// case: its number, which stays the same where it is renamed, its login
    /// as the forge writes it, and the name it shows. On GitHub and Forgejo
    /// it may be an organization's too.
    ///
    /// Each forge shows a token the accounts it may see, and a self-managed
    /// GitLab shows none to no token.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `login` is empty, `.` or `..`, longer than
    /// is read, or holds a character no login of the forge has, as
    /// [`user`](Self::user) says.
    pub fn account(&self, login: &str) -> Result<ReadingAccount, Error> {
        let named = login_segment(self.forge(), login)?;
        let tail = match self.forge() {
            Forge::GitLab => format!("/users?username={}", queried(login)?),
            Forge::GitHub | Forge::Forgejo => format!("/users/{named}"),
        };
        Ok(self.reading_account(Asked::Login(login.to_owned()), &tail))
    }

    /// The flow that reads the account numbered `id`, as
    /// [`account`](Self::account) reads one by its login: what a caller that
    /// kept an account's number asks for its login by, which may have been
    /// renamed since.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `id` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn account_by_id(&self, id: u64) -> Result<ReadingAccount, Error> {
        let number = numbered(id)?;
        let tail = match self.forge() {
            Forge::GitHub => format!("/user/{number}"),
            Forge::GitLab => format!("/users/{number}"),
            Forge::Forgejo => format!("/users/search?uid={number}"),
        };
        Ok(self.reading_account(Asked::Id(id), &tail))
    }

    /// The flow that reads the account `asked` for at `tail`.
    fn reading_account(&self, asked: Asked, tail: &str) -> ReadingAccount {
        ReadingAccount {
            forge: self.forge(),
            asked,
            request: self.request(Method::Get, format!("{}{tail}", self.base())),
        }
    }

    /// The flow that reads whose account the token it asks with is, by its
    /// number, its login and the name it shows, in one request and without
    /// the account's addresses: the account at `/user`, or on GitLab with a
    /// job token the job at `/job`, whose account it is.
    ///
    /// It needs a token that may read its own account: on GitHub one with
    /// `read:user`, or none for a fine-grained token. On GitLab an access
    /// token with `read_user`, or a job token; and on Forgejo one with
    /// `read:user`.
    ///
    /// GitHub answers `/user` with `403` to a job's `GITHUB_TOKEN`, an app
    /// installation's, as it is no account's. Its GraphQL API is then asked
    /// once whom the token acts as, and answers a job's
    /// `github-actions[bot]` with its number; no name is read there.
    #[must_use]
    pub fn login(&self) -> ReadingLogin {
        let base = self.base();
        let job = self.forge() == Forge::GitLab && self.job_token();
        let tail = if job { "job" } else { "user" };
        ReadingLogin {
            forge: self.forge(),
            job,
            request: self.request(Method::Get, format!("{base}/{tail}")),
            viewer: (self.forge() == Forge::GitHub)
                .then(|| graphql::request(self, VIEWER, &json!({})).repeatable()),
            refused: None,
        }
    }
}

#[cfg(test)]
mod tests;
