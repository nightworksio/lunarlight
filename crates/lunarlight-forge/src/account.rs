//! An account, as each forge names one, and whether it is a bot's; and an
//! enterprise, which GitHub names where an account may be.

use serde::Deserialize;

use crate::answer::Counted;
use crate::error::{Error, Kind};

/// An account on a forge: who opened, merged or wrote something.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Account {
    login: String,
    id: Option<u64>,
    bot: bool,
}

impl Account {
    /// Its login, as the forge writes it: GitHub's and Forgejo's `login`,
    /// GitLab's `username`.
    #[must_use]
    pub fn login(&self) -> &str {
        &self.login
    }

    /// The forge's number of it, where the answer names one: it stays the
    /// same where the login is renamed, and GitLab asks a member's role by
    /// it, not by the login.
    #[must_use]
    pub const fn id(&self) -> Option<u64> {
        self.id
    }

    /// Whether it is a bot's or an app's, as each forge marks one: GitHub's
    /// account of the kind `Bot`; a login ending in `[bot]`, as GitHub's
    /// apps and Forgejo's bots are named; and on GitLab a project's or a
    /// group's access token's bot, whose username holds `_bot_`, or one
    /// ending in `-bot`.
    #[must_use]
    pub const fn bot(&self) -> bool {
        self.bot
    }
}

/// An enterprise on GitHub, which an app may be installed on as it is on
/// an account. It has no login: its slug names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Enterprise {
    id: Option<u64>,
    slug: String,
    name: Option<String>,
}

impl Enterprise {
    /// Its id, where GitHub's answer names it.
    #[must_use]
    pub const fn id(&self) -> Option<u64> {
        self.id
    }

    /// Its slug, which names it in GitHub's URLs, as in
    /// `github.com/enterprises/<slug>`.
    #[must_use]
    pub fn slug(&self) -> &str {
        &self.slug
    }

    /// The name it shows, where GitHub's answer names it.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

/// Whom an app is installed on: an account or an enterprise.
pub(crate) enum Holder {
    /// An organization or a user.
    Account(Account),
    /// An enterprise.
    Enterprise(Enterprise),
}

/// Whom an app is installed on, as GitHub writes it: an account by its
/// `login`, or an enterprise, which has none, by its `slug`.
#[derive(Deserialize)]
pub(crate) struct HubHolder {
    id: Option<Counted>,
    login: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    slug: Option<String>,
    name: Option<String>,
}

impl HubHolder {
    /// The account or the enterprise it is.
    ///
    /// # Errors
    ///
    /// [`Kind::Malformed`] where it names neither a login nor a slug.
    pub(crate) fn read(self) -> Result<Holder, Error> {
        if let Some(login) = self.login {
            let user = HubUser {
                login,
                id: self.id,
                kind: self.kind,
            };
            return Ok(Holder::Account(user.into()));
        }
        let slug = self.slug.ok_or_else(|| Error::new(Kind::Malformed))?;
        Ok(Holder::Enterprise(Enterprise {
            id: self.id.map(|id| id.0),
            slug,
            name: self.name,
        }))
    }
}

/// The kind of account GitHub names a bot's or an app's.
const BOT: &str = "Bot";

/// What a bot's login ends with, on Forgejo too, which names no account
/// kind.
const BOT_SUFFIX: &str = "[bot]";

/// What a GitLab project's or group's access token bot's username holds.
const TOKEN_BOT: &str = "_bot_";

/// What a GitLab service's bot's username ends with.
const GITLAB_BOT_ENDS: [&str; 2] = ["-bot", "[bot]"];

/// An account, as GitHub and Forgejo name one.
#[derive(Deserialize)]
pub(crate) struct HubUser {
    login: String,
    id: Option<Counted>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

/// The account GitHub or Forgejo tied a commit to, or none: GitHub writes
/// `null` or an empty object where its author's address is no account's.
#[derive(Deserialize)]
pub(crate) struct HubTied {
    login: Option<String>,
    id: Option<Counted>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

impl HubTied {
    /// The account it is, or nothing where it is an empty object.
    ///
    /// # Errors
    ///
    /// [`Kind::Malformed`] where it is part of an account and names no
    /// login: a commit somebody's account is tied to is not to be read as
    /// nobody's.
    pub(crate) fn read(self) -> Result<Option<Account>, Error> {
        match self.login {
            Some(login) => Ok(Some(
                HubUser {
                    login,
                    id: self.id,
                    kind: self.kind,
                }
                .into(),
            )),
            None if self.id.is_none() && self.kind.is_none() => Ok(None),
            None => Err(Error::malformed(Some("login"))),
        }
    }
}

impl Account {
    /// The account GitHub or Forgejo names by its login alone, as a push's
    /// commits do.
    #[cfg(any(test, feature = "events"))]
    pub(crate) fn named(login: String) -> Self {
        HubUser {
            login,
            id: None,
            kind: None,
        }
        .into()
    }
}

impl From<HubUser> for Account {
    fn from(user: HubUser) -> Self {
        let bot = user.kind.as_deref() == Some(BOT) || user.login.ends_with(BOT_SUFFIX);
        Self {
            login: user.login,
            id: user.id.map(|id| id.0),
            bot,
        }
    }
}

/// An account, as GitLab names one.
#[derive(Deserialize)]
pub(crate) struct LabUser {
    username: String,
    id: Option<Counted>,
}

impl From<LabUser> for Account {
    fn from(user: LabUser) -> Self {
        let bot = user.username.contains(TOKEN_BOT)
            || GITLAB_BOT_ENDS
                .iter()
                .any(|end| user.username.ends_with(end));
        Self {
            login: user.username,
            id: user.id.map(|id| id.0),
            bot,
        }
    }
}

/// A label, as GitHub and Forgejo name one.
#[derive(Deserialize)]
pub(crate) struct HubLabel {
    pub(crate) name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hub(login: &str, kind: Option<&str>) -> Account {
        HubUser {
            login: login.to_owned(),
            id: None,
            kind: kind.map(str::to_owned),
        }
        .into()
    }

    fn lab(username: &str) -> Account {
        LabUser {
            username: username.to_owned(),
            id: None,
        }
        .into()
    }

    #[test]
    fn a_bot_is_told_as_each_forge_marks_one() {
        assert!(hub("renovate", Some("Bot")).bot());
        assert!(hub("dependabot[bot]", Some("User")).bot());
        assert!(hub("forgejo-actions[bot]", None).bot());
        assert!(!hub("octocat", Some("User")).bot());
        assert!(!hub("botanist", None).bot());
        assert_eq!(hub("octocat", None).login(), "octocat");
        assert!(lab("project_42_bot_0123abcd").bot());
        assert!(lab("review-bot").bot());
        assert!(lab("ci[bot]").bot());
        assert!(!lab("bottom").bot());
        assert_eq!(lab("root").login(), "root");
    }

    #[test]
    fn an_account_s_number_is_read_where_the_forge_names_it() {
        let hub: HubUser = crate::answer::json(br#"{"login": "a", "id": 7}"#).unwrap();
        assert_eq!(Account::from(hub).id(), Some(7));
        let lab: LabUser = crate::answer::json(br#"{"username": "a", "id": 8}"#).unwrap();
        assert_eq!(Account::from(lab).id(), Some(8));
        let unnamed: HubUser = crate::answer::json(br#"{"login": "a"}"#).unwrap();
        assert_eq!(Account::from(unnamed).id(), None);
        let past = format!(r#"{{"login": "a", "id": {}}}"#, crate::MOST_NUMBER + 1);
        assert!(crate::answer::json::<HubUser>(past.as_bytes()).is_err());
    }

    #[test]
    fn whom_a_commit_is_tied_to_is_an_account_or_nobody() {
        let read = |body: &str| {
            crate::answer::json::<HubTied>(body.as_bytes())
                .unwrap()
                .read()
        };
        let tied = read(r#"{"login": "web-flow", "id": 7, "type": "User"}"#);
        assert_eq!(
            tied.unwrap(),
            Some(Account {
                login: "web-flow".to_owned(),
                id: Some(7),
                bot: false
            })
        );
        assert_eq!(read("{}").unwrap(), None);
        for part in [r#"{"id": 7}"#, r#"{"type": "User"}"#] {
            let refused = read(part).unwrap_err();
            assert_eq!(
                (refused.reason(), refused.detail()),
                (Kind::Malformed, Some("login"))
            );
        }
        assert!(Account::named("ci[bot]".to_owned()).bot());
        assert_eq!(Account::named("ada".to_owned()).id(), None);
    }

    #[test]
    fn whom_an_app_is_installed_on_is_an_account_or_an_enterprise() {
        let read = |body: &[u8]| {
            crate::answer::json::<HubHolder>(body)
                .unwrap()
                .read()
                .map(|holder| match holder {
                    Holder::Account(account) => format!(
                        "account {} {:?} {}",
                        account.login(),
                        account.id(),
                        account.bot()
                    ),
                    Holder::Enterprise(enterprise) => format!(
                        "enterprise {} {:?} {:?}",
                        enterprise.slug(),
                        enterprise.id(),
                        enterprise.name()
                    ),
                })
        };
        assert_eq!(
            read(br#"{"login": "acme", "id": 7, "type": "Bot", "slug": "acme", "name": "Acme"}"#)
                .unwrap(),
            "account acme Some(7) true"
        );
        assert_eq!(
            read(br#"{"id": 42, "slug": "octo-business", "name": "Octo Business"}"#).unwrap(),
            r#"enterprise octo-business Some(42) Some("Octo Business")"#
        );
        assert_eq!(
            read(br#"{"slug": "octo-business"}"#).unwrap(),
            "enterprise octo-business None None"
        );
        let neither = read(br#"{"id": 42, "name": "Octo Business"}"#).err();
        assert_eq!(neither.map(|error| error.reason()), Some(Kind::Malformed));
    }
}
