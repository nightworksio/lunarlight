//! Microsoft's Bot Framework: the token it sends with each activity a
//! channel, such as Microsoft Teams, posts to a bot, checked under the
//! framework's rules
//! (<https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication>,
//! "Authenticate requests from the Bot Connector service to your bot").
//!
//! The token is the bearer token of the delivery's one `Authorization`. It
//! is issued by the cloud's issuer for the bot's app id, signed with RS256
//! by a key of the framework's key set, and held to its times give or take
//! five minutes ("Step 4"). It names neither whom it is about nor when it
//! was issued, so it is held as a bearer token of RFC 7519, as
//! `lunarlight-openid`'s [`Rules::jwt`] holds one.
//!
//! Each key of the set names the channels it is endorsed for, and a token
//! from a channel is checked with the keys endorsed for that channel alone
//! ("Step 3"): a key that signs for one channel vouches for nothing another
//! posts. [`BotFramework::endorsed`] keeps those keys of the set, and
//! [`BotFramework::endorsement`] names the ids of the others too, so a
//! caller tells a key the framework does not publish from one it publishes
//! for other channels alone. The set is the caller's to fetch, from the
//! `jwks_uri` of the cloud's [`metadata`](BotFramework::metadata) document,
//! and to keep.
//!
//! The token vouches for the service an activity is answered through, by
//! its [`SERVICE_URL`] claim. The activity names the same in its body,
//! which the token says nothing of, so the caller that reads the activity
//! holds the one to the other, and answers through no other service.

use std::collections::BTreeSet;
use std::time::Duration;

use lunarlight_clock::Clock;
use lunarlight_crypto::{Algorithm, JwkSet, Limits, Verifier};
use lunarlight_http::Headers;
use lunarlight_json::strict::{Mark, unique_bounded};
use lunarlight_openid::{IdToken, Rules};
use serde_json::Value;

use super::bearer;
use crate::refused::VerifyError;

/// The claim of a Bot Framework token that names the service the activity
/// it came with is answered through.
///
/// It is written in lower case, `serviceurl`, as the Bot Connector writes
/// it and Microsoft's own SDKs read it (`AuthenticationConstants.ServiceUrlClaim`),
/// though the authentication page spells it `serviceUrl`. A claim's name is
/// compared as it is written, so a token that names `serviceUrl` vouches
/// for no service. The activity's own `serviceUrl` member is spelt as the
/// page spells it.
pub const SERVICE_URL: &str = "serviceurl";

/// How far the Bot Framework's clock and this one may differ: the five
/// minutes its authentication page names ("Step 4").
pub const BOT_FRAMEWORK_LEEWAY: Duration = Duration::from_secs(300);

/// The member of a key of the set that names the channels it is endorsed
/// for.
const ENDORSEMENTS: &str = "endorsements";

/// The member of a key of the set that names it.
const KEY_ID: &str = "kid";

/// The keys of the Bot Framework's key set that are endorsed for one
/// channel, and the ids of those it publishes that are not: what
/// [`BotFramework::endorsement`] answers.
///
/// A token signed with a key of neither is signed with one the framework
/// does not publish, or not yet: the sign to fetch the set again, now and
/// then. One signed with a key passed over is signed with one the framework
/// publishes for other channels alone, and no fetch changes that.
#[derive(Debug, Clone)]
pub struct Endorsement {
    keys: JwkSet,
    passed_over: Vec<String>,
}

impl Endorsement {
    /// The keys endorsed for the channel, which
    /// [`BotFramework::verify`] checks a token with.
    #[must_use]
    pub const fn keys(&self) -> &JwkSet {
        &self.keys
    }

    /// The keys endorsed for the channel, taken.
    #[must_use]
    pub fn into_keys(self) -> JwkSet {
        self.keys
    }

    /// The ids of the keys the set publishes that are not endorsed for the
    /// channel, each once, in the order the set lists them. An id that a
    /// key endorsed for the channel has as well is not among them, and a
    /// key with no id is not named.
    #[must_use]
    pub fn passed_over(&self) -> &[String] {
        &self.passed_over
    }

    /// Whether `key_id` names a key the set publishes for other channels
    /// alone: a token that names one, as [`Screened::key_id`] reads it, is
    /// [`VerifyError::UnknownKey`] for the channel, and is not the sign to fetch
    /// the set again.
    ///
    /// [`Screened::key_id`]: lunarlight_openid::Screened::key_id
    #[must_use]
    pub fn passes_over(&self, key_id: &str) -> bool {
        self.passed_over.iter().any(|id| id == key_id)
    }
}

/// A cloud of Microsoft's Bot Framework: who issues the token sent with
/// each activity a channel posts to a bot registered there, and where the
/// keys that sign it are named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum BotFramework {
    /// Microsoft's public cloud.
    #[default]
    Public,
    /// Azure Government, which Office 365 GCC High and the Department of
    /// Defense's environment are both served from.
    UsGovernment,
}

impl BotFramework {
    /// Every cloud, in the order they are declared.
    pub const ALL: [Self; 2] = [Self::Public, Self::UsGovernment];

    /// The cloud's name, in `snake_case`: what every language names it by.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::UsGovernment => "us_government",
        }
    }

    /// The issuer each token names: the public cloud's from the
    /// authentication page ("Step 4"), and Azure Government's from
    /// <https://learn.microsoft.com/en-us/azure/bot-service/how-to-deploy-gov-cloud-high?view=azure-bot-service-4.0>,
    /// `ToBotFromChannelTokenIssuer`.
    #[must_use]
    pub const fn issuer(self) -> &'static str {
        match self {
            Self::Public => "https://api.botframework.com",
            Self::UsGovernment => "https://api.botframework.us",
        }
    }

    /// The address of the cloud's metadata document, whose `jwks_uri`
    /// names the key set that signs each token (the authentication page,
    /// "Step 2"; the Azure Government page,
    /// `ToBotFromChannelOpenIdMetadataUrl`).
    #[must_use]
    pub const fn metadata(self) -> &'static str {
        match self {
            Self::Public => "https://login.botframework.com/v1/.well-known/openidconfiguration",
            Self::UsGovernment => {
                "https://login.botframework.azure.us/v1/.well-known/openidconfiguration"
            }
        }
    }

    /// The rules a token of this cloud for the bot `app_id` is held to:
    /// issued by the cloud's [`issuer`](Self::issuer) for the bot, as a
    /// bearer token of RFC 7519, signed with RS256 alone, its times held
    /// give or take [`BOT_FRAMEWORK_LEEWAY`].
    #[must_use]
    pub fn rules(self, app_id: impl Into<String>) -> Rules {
        Rules::jwt(self.issuer(), app_id)
            .algorithms(&[Algorithm::RsaPkcs1Sha256])
            .leeway(BOT_FRAMEWORK_LEEWAY)
    }

    /// The keys of the framework's key set `keys`, as it publishes them,
    /// that are endorsed for the channel `channel`, such as `msteams`, by
    /// its id: those whose `endorsements` list names it. A token signed
    /// with a key endorsed for other channels alone names a key that is not
    /// among them, and is [`VerifyError::UnknownKey`].
    ///
    /// The set is read as `lunarlight-crypto` reads one, within its
    /// [`Limits`]: a key it cannot read is passed over, and a token that
    /// names one endorsed for the channel is [`VerifyError::UnusableKey`].
    ///
    /// # Errors
    ///
    /// [`VerifyError::UnusableKey`] where `keys` passes the limits, is not a
    /// JSON object with a list of `keys`, or names a key of an object in it
    /// twice.
    pub fn endorsed(keys: &[u8], channel: &str) -> Result<JwkSet, VerifyError> {
        Self::endorsement(keys, channel).map(Endorsement::into_keys)
    }

    /// The keys of the framework's key set `keys` that are endorsed for the
    /// channel `channel`, as [`endorsed`](Self::endorsed) keeps them, and
    /// the ids of the keys it publishes for other channels alone, or for
    /// none: a token that names one of them is refused as a token signed
    /// with a key that does not exist is, and the caller tells the two
    /// apart by [`Endorsement::passes_over`].
    ///
    /// # Errors
    ///
    /// As [`endorsed`](Self::endorsed).
    pub fn endorsement(keys: &[u8], channel: &str) -> Result<Endorsement, VerifyError> {
        let limits = Limits::new();
        if keys.len() > limits.most_bytes() {
            return Err(VerifyError::UnusableKey);
        }
        let Ok(Value::Object(mut set)) = unique_bounded(keys, Mark::Refused) else {
            return Err(VerifyError::UnusableKey);
        };
        let Some(Value::Array(listed)) = set.remove("keys") else {
            return Err(VerifyError::UnusableKey);
        };
        if listed.len() > limits.most_keys() {
            return Err(VerifyError::UnusableKey);
        }
        let (kept, others): (Vec<Value>, Vec<Value>) = listed.into_iter().partition(|key| {
            key.get(ENDORSEMENTS)
                .and_then(Value::as_array)
                .is_some_and(|named| named.iter().any(|one| one.as_str() == Some(channel)))
        });
        let id = |key: &Value| key.get(KEY_ID).and_then(Value::as_str).map(str::to_owned);
        // An id is named once, and not where a key endorsed for the channel
        // has it too: the token that names it may be signed by that key.
        let mut named: BTreeSet<String> = kept.iter().filter_map(id).collect();
        let passed_over = others
            .iter()
            .filter_map(id)
            .filter(|other| named.insert(other.clone()))
            .collect();
        let written = serde_json::json!({ "keys": kept }).to_string();
        Ok(Endorsement {
            keys: JwkSet::read(written.as_bytes())?,
            passed_over,
        })
    }

    /// The token the delivery `headers` carries, where one of `keys`, those
    /// [`endorsed`](Self::endorsed) for the channel the activity names,
    /// signed it, as `verifier` checks the signature, and it says what the
    /// [`rules`](Self::rules) for the bot `app_id` ask, at the time `clock`
    /// tells once the signature holds.
    ///
    /// Its [`id`](IdToken::id) is written as every ID token's is, but it is
    /// no delivery's id: the Bot Connector sends one token with every
    /// activity while it lasts, about an hour, so taking it once, as
    /// [`Verified::once`](crate::Verified::once) takes a delivery, would
    /// refuse every activity after the first. One
    /// the Connector sends again is told by the activity's own `id`. That
    /// refuses no replay: nothing signs the body, so whoever has seen the
    /// token writes any `id` they like for as long as it lasts.
    /// Its [`SERVICE_URL`] claim, read with [`IdToken::claim`], is the
    /// service the activity is answered through.
    ///
    /// # Errors
    ///
    /// [`VerifyError::Missing`] or [`VerifyError::Repeated`] where the delivery
    /// carries no `Authorization` or more than one,
    /// [`VerifyError::Malformed`] where it carries no bearer token, and then as
    /// [`Rules::check`] refuses the token.
    pub fn verify(
        self,
        verifier: &impl Verifier,
        headers: &Headers,
        app_id: &str,
        keys: &JwkSet,
        clock: &impl Clock,
    ) -> impl Future<Output = Result<IdToken, VerifyError>> + Send {
        self.vouched(verifier, headers, app_id, keys, clock)
    }

    /// What [`BotFramework::verify`] answers, as a future of a type nobody
    /// names, which `verify` promises is `Send`.
    async fn vouched(
        self,
        verifier: &impl Verifier,
        headers: &Headers,
        app_id: &str,
        keys: &JwkSet,
        clock: &impl Clock,
    ) -> Result<IdToken, VerifyError> {
        let token = bearer(headers)?;
        let rules = self.rules(app_id);
        Ok(rules.check(verifier, token.expose(), keys, clock).await?)
    }
}

lunarlight_named::named!(BotFramework);

#[cfg(test)]
mod tests;
