//! An account, as each forge names one, and whether it is a bot's.

use serde::Deserialize;

use crate::answer::Counted;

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

impl HubUser {
    /// Its login alone.
    pub(crate) fn into_login(self) -> String {
        self.login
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
}
