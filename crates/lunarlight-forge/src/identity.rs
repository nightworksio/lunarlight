//! Whose account a token is: its number, its login, the name it shows and
//! the address its forge says is its own.
//!
//! A sign-in through a forge's OAuth hands back a token and says nothing
//! of who signed in: GitHub's OAuth is not `OpenID` Connect, and its
//! answer names no subject. So the account is asked for with the token
//! itself, and its number is the subject, which stays the same where the
//! login is renamed.
//!
//! An address is taken only where the forge itself marks it the account's
//! own, and never otherwise, as an address a stranger typed is one they may
//! claim an account by:
//!
//! - GitHub lists the account's addresses apart from the account, each
//!   with whether it is `primary` and `verified`. GitHub verifies an
//!   address by a link it mails to it.
//! - Forgejo lists them the same way. It marks an address verified by a
//!   link it mails where the instance asks for confirmation; an instance
//!   that asks for none marks each address verified as it is added.
//! - GitLab writes the account's address beside `confirmed_at`, when it
//!   was confirmed, and `null` where it was not. GitLab.com confirms an
//!   address by a link it mails; a self-managed GitLab whose administrator
//!   asks for no confirmation confirms an address nobody proved theirs.
//!
//! So on a self-hosted GitLab or Forgejo the mark is as strong as the
//! instance's settings, and a caller that trusts an address trusts whoever
//! administers the instance it signed in at.

use lunarlight_http::{Flow, Method, Request, Response, Step};
use serde::Deserialize;

use crate::answer::{at_any, checked, filled, json, number};
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};

/// The most bytes of an account's login that are read: GitLab's usernames
/// are the longest, at 255 characters of ASCII.
pub const MOST_LOGIN: usize = 255;

/// The most bytes of the name an account shows that are read: 255
/// characters, the longest a forge takes, in any script.
pub const MOST_DISPLAY_NAME: usize = 1024;

/// The most bytes of an address that are read: the longest a mail server
/// takes, as RFC 5321 bounds a path.
pub const MOST_EMAIL: usize = 254;

/// The most addresses of an account that are asked for and read: one page
/// of GitHub's.
pub const MOST_EMAILS: usize = 100;

/// The scopes a GitHub token needs for [`Api::identity`]: `read:user` for
/// the account, and `user:email` for its addresses, which GitHub lists to
/// no token without it.
pub const GITHUB_IDENTITY_SCOPES: [&str; 2] = ["read:user", "user:email"];

/// The scope a GitLab token needs for [`Api::identity`]: `read_user`,
/// which reads the account with its address.
pub const GITLAB_IDENTITY_SCOPES: [&str; 1] = ["read_user"];

/// The scope a Forgejo token needs for [`Api::identity`]: `read:user`,
/// which reads the account and lists its addresses.
pub const FORGEJO_IDENTITY_SCOPES: [&str; 1] = ["read:user"];

/// The scopes a token of `forge`'s needs for [`Api::identity`], as the
/// forge names them: what a sign-in asks the forge for.
///
/// Where it is asked, the endpoint a browser is sent to and the one a code
/// is exchanged at, on the forge's public host or on an instance of one's
/// own, is what `vendors::forge::Instance` of `lunarlight-oauth` names for
/// the same [`Forge`].
#[must_use]
pub const fn identity_scopes(forge: Forge) -> &'static [&'static str] {
    match forge {
        Forge::GitHub => &GITHUB_IDENTITY_SCOPES,
        Forge::GitLab => &GITLAB_IDENTITY_SCOPES,
        Forge::Forgejo => &FORGEJO_IDENTITY_SCOPES,
    }
}

/// The account a token is: who signed in.
///
/// Its login and its name are as the forge wrote them, texts their holder
/// chose, so a caller shows them as a stranger's.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Identity {
    id: u64,
    login: String,
    name: Option<String>,
    email: Option<String>,
}

impl Identity {
    /// The forge's number of the account, which stays the same where the
    /// login is renamed: what a caller keeps as the subject of a sign-in,
    /// beside the forge and the instance it is of.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its login, as the forge writes it: GitHub's and Forgejo's `login`,
    /// GitLab's `username`. Its holder may rename it, and another account
    /// may take the name after.
    #[must_use]
    pub fn login(&self) -> &str {
        &self.login
    }

    /// The name it shows, where it gave one: GitHub's and GitLab's `name`,
    /// Forgejo's `full_name`.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Its primary address, where the forge marks it verified, and nothing
    /// otherwise: where the account has none, where its primary address is
    /// not verified, and where the forge does not say.
    #[must_use]
    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }
}

/// The account, as GitHub answers the token's own.
#[derive(Deserialize)]
pub(crate) struct HubSelf {
    #[serde(deserialize_with = "number")]
    pub(crate) id: u64,
    pub(crate) login: String,
    #[serde(default, deserialize_with = "filled")]
    pub(crate) name: Option<String>,
}

/// The account, as Forgejo answers the token's own.
#[derive(Deserialize)]
pub(crate) struct ForgejoSelf {
    #[serde(deserialize_with = "number")]
    pub(crate) id: u64,
    pub(crate) login: String,
    #[serde(default, deserialize_with = "filled")]
    pub(crate) full_name: Option<String>,
}

/// The account, as GitLab answers the token's own, with its address and
/// when that was confirmed.
#[derive(Deserialize)]
struct LabSelf {
    #[serde(deserialize_with = "number")]
    id: u64,
    username: String,
    #[serde(default, deserialize_with = "filled")]
    name: Option<String>,
    email: Option<String>,
    confirmed_at: Option<String>,
}

/// One of an account's addresses, as GitHub and Forgejo list them.
#[derive(Deserialize)]
struct Address {
    email: String,
    primary: bool,
    verified: bool,
}

/// `written`, an address a forge marks verified, as one a caller may keep.
///
/// A control character or a space in it would end a header it is written
/// into, or part it in two, so it is no address.
///
/// # Errors
///
/// [`Kind::TooLong`] where it is longer than [`MOST_EMAIL`], and
/// [`Kind::Malformed`] where it is empty, or holds a control character or
/// a space.
fn address(written: String) -> Result<String, Error> {
    if written.len() > MOST_EMAIL {
        return Err(Error::new(Kind::TooLong));
    }
    let unwritable = |character: char| character.is_control() || character == ' ';
    if written.is_empty() || written.contains(unwritable) {
        return Err(Error::new(Kind::Malformed));
    }
    Ok(written)
}

/// The account `body` holds, as `forge` answers the token's own: with its
/// address on GitLab, where it is confirmed, and with none on GitHub and
/// Forgejo, which list an account's addresses apart.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is no account, its number is not a whole
/// number of none or more, or the time its address was confirmed at is not
/// one; [`Kind::TooLong`] where its login is longer than [`MOST_LOGIN`] or
/// its name than [`MOST_DISPLAY_NAME`]; and as [`address`] refuses an
/// address that is taken.
fn account(forge: Forge, body: &[u8]) -> Result<Identity, Error> {
    let (id, login, name, email) = match forge {
        Forge::GitHub => {
            let read: HubSelf = json(body)?;
            (read.id, read.login, read.name, None)
        }
        Forge::Forgejo => {
            let read: ForgejoSelf = json(body)?;
            (read.id, read.login, read.full_name, None)
        }
        Forge::GitLab => {
            let read: LabSelf = json(body)?;
            let confirmed = at_any(read.confirmed_at.as_deref())?;
            let email = read.email.filter(|_| confirmed.is_some());
            (read.id, read.username, read.name, email)
        }
    };
    let named_long = name
        .as_ref()
        .is_some_and(|name| name.len() > MOST_DISPLAY_NAME);
    if login.len() > MOST_LOGIN || named_long {
        return Err(Error::new(Kind::TooLong));
    }
    let email = email.map(address).transpose()?;
    Ok(Identity {
        id,
        login,
        name,
        email,
    })
}

/// The primary address among those `body` lists, where it is verified, and
/// nothing where the account has no primary address or it is not verified.
/// No other address is taken in its place.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is no list of addresses, each with whether
/// it is primary and verified, or marks more than one primary, as no
/// account has two; [`Kind::TooLong`] where it lists more than
/// [`MOST_EMAILS`]; and as [`address`] refuses the address that is taken.
fn primary(body: &[u8]) -> Result<Option<String>, Error> {
    let listed: Vec<Address> = json(body)?;
    if listed.len() > MOST_EMAILS {
        return Err(Error::new(Kind::TooLong));
    }
    let mut primaries = listed.into_iter().filter(|one| one.primary);
    let first = primaries.next();
    if primaries.next().is_some() {
        return Err(Error::new(Kind::Malformed));
    }
    first
        .filter(|one| one.verified)
        .map(|one| address(one.email))
        .transpose()
}

/// The flow that reads whose account its token is: the account, and on
/// GitHub and Forgejo the list of its addresses after it.
///
/// Its `Debug` shows no token.
#[derive(Debug)]
pub struct Identifying {
    forge: Forge,
    account: Request,
    emails: Option<Request>,
    found: Option<Identity>,
}

impl Flow for Identifying {
    type Output = Identity;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.found = None;
        self.account.clone()
    }

    /// # Errors
    ///
    /// As the forge refuses either request: [`Kind::Unauthorized`] a token
    /// it does not take, and [`Kind::Forbidden`] or [`Kind::Answered`] one
    /// without the scope, as each forge answers it. [`Kind::Malformed`]
    /// where an answer is not the account or the list of addresses it
    /// should be, its number is not a whole number of none or more, an
    /// address taken is none, or two addresses are marked primary; and
    /// [`Kind::TooLong`] where an answer, the login, the name, the address
    /// taken or the list of addresses is longer than is read.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let body = checked(self.forge, &response)?;
        if let Some(found) = self.found.take() {
            let email = primary(body)?;
            return Ok(Step::Done(Identity { email, ..found }));
        }
        let found = account(self.forge, body)?;
        Ok(match &self.emails {
            Some(emails) => {
                self.found = Some(found);
                Step::Send(emails.clone())
            }
            None => Step::Done(found),
        })
    }
}

impl Api {
    /// The flow that reads whose account the token it asks with is: the
    /// account's number, its login, the name it shows, and its primary
    /// address where the forge marks it verified. It is what a sign-in
    /// that handed back a token and no subject is finished with.
    ///
    /// GitHub is asked for the account and then for its addresses, of which
    /// the one both `primary` and `verified` is taken; Forgejo the same;
    /// and GitLab for the account alone, whose address is taken where
    /// `confirmed_at` says when it was confirmed. At most [`MOST_EMAILS`]
    /// addresses are asked for, so an account with more whose primary
    /// address is past them reads as one with none. The token needs the
    /// scopes [`identity_scopes`] names.
    ///
    /// A token read for one forge is bound to its hosts where it is read,
    /// so that an API written at another address carries it nowhere:
    ///
    /// ```
    /// use lunarlight_forge::{Api, Flow, Token};
    /// use lunarlight_secret::Secret;
    ///
    /// let token: Secret<String> = Secret::named("FORGE_USER_TOKEN", "not-a-real-token");
    /// let token = token.only_to(["api.github.com"])?;
    /// let api = Api::github().token(Token::Access(token))?;
    /// let first = api.identity().start();
    /// assert_eq!(first.url.expose().as_str(), "https://api.github.com/user");
    /// assert_eq!(first.misdirected(), None);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn identity(&self) -> Identifying {
        let base = self.base();
        let emails = match self.forge() {
            Forge::GitHub => Some(format!("{base}/user/emails?per_page={MOST_EMAILS}")),
            Forge::Forgejo => Some(format!("{base}/user/emails")),
            Forge::GitLab => None,
        };
        Identifying {
            forge: self.forge(),
            account: self.request(Method::Get, format!("{base}/user")),
            emails: emails.map(|url| self.request(Method::Get, url)),
            found: None,
        }
    }
}

#[cfg(test)]
mod tests;
