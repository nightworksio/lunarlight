//! An account, as each forge names one, and whether it is a bot's.

use serde::Deserialize;

/// An account on a forge: who opened, merged or wrote something.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Account {
    login: String,
    bot: bool,
}

impl Account {
    /// Its login, as the forge writes it: GitHub's and Forgejo's `login`,
    /// GitLab's `username`.
    #[must_use]
    pub fn login(&self) -> &str {
        &self.login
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
            bot,
        }
    }
}

/// An account, as GitLab names one.
#[derive(Deserialize)]
pub(crate) struct LabUser {
    username: String,
}

impl From<LabUser> for Account {
    fn from(user: LabUser) -> Self {
        let bot = user.username.contains(TOKEN_BOT)
            || GITLAB_BOT_ENDS
                .iter()
                .any(|end| user.username.ends_with(end));
        Self {
            login: user.username,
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
            kind: kind.map(str::to_owned),
        }
        .into()
    }

    fn lab(username: &str) -> Account {
        LabUser {
            username: username.to_owned(),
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
}
