//! The Slack app a message was posted by.
//!
//! A Slack message a bot posted names the bot and the app the bot belongs
//! to, and an application that keeps to what its own app posted tells a
//! message by both. `auth.test` names a token's bot and not its app, so
//! the app is asked of `bots.info` apart, once, and kept with the account:
//! an [`Account`] that names its app finds the messages of that app alone.

use lunarlight_http::{Request, Response};

use crate::act::escaped;
use crate::answer::{MOST_ANSWER_BYTES, MOST_ID_BYTES, member, object};
use crate::error::{Error, Kind};
use crate::history::{Account, Found, text_at};
use crate::mention::slack_id;
use crate::target::Target;
use crate::vendor::Vendor;

/// Whether `id` is written as a Slack app's id: `A`, then at least two
/// upper-case ASCII letters or digits, at most [`MOST_ID_BYTES`].
pub(crate) fn app_id(id: &str) -> bool {
    id.len() <= MOST_ID_BYTES && slack_id(id, &['A'])
}

impl Account {
    /// The Slack app the account's bot belongs to, by its id, where
    /// [`Target::read_app`] read it or the caller kept it.
    #[must_use]
    pub fn app(&self) -> Option<&str> {
        self.app.as_deref()
    }

    /// The same Slack account, of the app `app`, as an earlier answer gave
    /// it and the caller kept it. Of the messages read back, those that
    /// name another app, or none, are not the account's.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for an account of another vendor;
    /// [`Kind::BadId`] where `app` is not written as Slack writes an app's id: `A`, then at least two upper-case ASCII
    /// letters or digits, at most [`MOST_ID_BYTES`].
    pub fn of_app(mut self, app: &str) -> Result<Self, Error> {
        let vendor = self.vendor();
        if vendor != Vendor::Slack {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        if !app_id(app) {
            return Err(Error::of(Kind::BadId, vendor));
        }
        self.app = Some(app.to_owned());
        Ok(self)
    }
}

impl Found {
    /// The app that posted it, by its id, where the message names one: a
    /// Slack message's `app_id`, a Gotify notice's `appid`.
    #[must_use]
    pub fn app(&self) -> Option<&str> {
        self.app.as_deref()
    }
}

impl Target {
    /// The request that asks which Slack app the bot `account` belongs to:
    /// `bots.info`, which asks for the scope `users:read`, of the target's
    /// workspace where it is [`in_team`](Self::in_team)
    /// (<https://docs.slack.dev/reference/methods/bots.info/>). It reads
    /// at most [`MOST_ANSWER_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but Slack's Web API;
    /// [`Kind::BadId`] where `account` is another vendor's or has no id.
    pub fn app(&self, account: &Account) -> Result<Request, Error> {
        let (base, bot) = self.app_of(account)?;
        let url = format!(
            "{base}/bots.info?bot={}{}",
            escaped(bot),
            self.team_query('&')
        );
        Ok(self.reading(url, MOST_ANSWER_BYTES))
    }

    /// `account`, of the app `response`, the answer to the request
    /// [`app`](Self::app) wrote for it, names.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) for a refusal, such as
    /// [`Kind::AuthFailed`] with the scope Slack [`needed`](Error::needed);
    /// [`Kind::BadId`] where the answer is of another bot or names no app
    /// as Slack writes one; and as [`app`](Self::app).
    pub fn read_app(&self, account: &Account, response: &Response) -> Result<Account, Error> {
        let (_, bot) = self.app_of(account)?;
        self.read(response)?;
        let app = response
            .body
            .as_deref()
            .and_then(object)
            .and_then(|read| {
                let told = member(&read, "bot").filter(|told| text_at(told, "id") == Some(bot))?;
                text_at(&told, "app_id")
                    .filter(|app| app_id(app))
                    .map(ToOwned::to_owned)
            })
            .ok_or_else(|| {
                Error::of(Kind::BadId, self.vendor).answered(response.status, None, None, None)
            })?;
        let mut named = account.clone();
        named.app = Some(app);
        Ok(named)
    }

    /// The base of Slack's Web API and the bot of `account`, where the
    /// target is one and the account has one.
    fn app_of<'a>(&'a self, account: &'a Account) -> Result<(&'a str, &'a str), Error> {
        self.tokened()?;
        let (Some(base), Vendor::Slack) = (self.api_base(), self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        Ok((base, self.owner(account)?))
    }
}

#[cfg(test)]
mod tests;
