//! The targets the tests of several flows post to and read from.

use lunarlight_secret::Secret;

use crate::{Statuses, Target};

/// `text`, held as a secret.
pub(crate) fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

/// A Slack channel, by a bot's token.
pub(crate) fn slack() -> Target {
    Target::slack(secret("xoxb-hidden"), "C0123").unwrap()
}

/// A Discord channel, by a bot's token.
pub(crate) fn discord() -> Target {
    Target::discord(secret("hidden"), "222").unwrap()
}

/// A Matrix room.
pub(crate) fn matrix() -> Target {
    Target::matrix("https://m.example", secret("hidden"), "!room:m.example").unwrap()
}

/// A Mastodon account, which writes statuses as the server's defaults say.
pub(crate) fn mastodon() -> Target {
    Target::mastodon("https://social.example", secret("hidden"), Statuses::new()).unwrap()
}
