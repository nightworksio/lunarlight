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
//! [`Rules::jwt`] holds one.
//!
//! Each key of the set names the channels it is endorsed for, and a token
//! from a channel is checked with the keys endorsed for that channel alone
//! ("Step 3"): a key that signs for one channel vouches for nothing another
//! posts. [`BotFramework::endorsed`] keeps those keys of the set. The set
//! is the caller's to fetch, from the `jwks_uri` of the cloud's
//! [`metadata`](BotFramework::metadata) document, and to keep.
//!
//! The token vouches for the service an activity is answered through, by
//! its [`SERVICE_URL`] claim. The activity names the same in its body,
//! which the token says nothing of, so the caller that reads the activity
//! holds the one to the other, and answers through no other service.

use std::time::Duration;

use lunarlight_clock::Clock;
use lunarlight_crypto::{Algorithm, JwkSet, Limits, Verifier};
use lunarlight_http::Headers;
use serde_json::Value;

use super::{IdToken, Rules, bearer};
use crate::refused::Refused;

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

    /// The cloud that `name` names, as [`name`](Self::name) writes it.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|cloud| cloud.name() == name)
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
    /// among them, and is [`Refused::UnknownKey`].
    ///
    /// The set is read as `lunarlight-crypto` reads one, within its
    /// [`Limits`]: a key it cannot read is passed over, and a token that
    /// names one endorsed for the channel is [`Refused::UnusableKey`].
    ///
    /// # Errors
    ///
    /// [`Refused::UnusableKey`] where `keys` passes the limits, is not a
    /// JSON object with a list of `keys`, or names a key of an object in it
    /// twice.
    pub fn endorsed(keys: &[u8], channel: &str) -> Result<JwkSet, Refused> {
        let limits = Limits::new();
        if keys.len() > limits.most_bytes() {
            return Err(Refused::UnusableKey);
        }
        let Ok(Value::Object(mut set)) = crate::unique::read(keys) else {
            return Err(Refused::UnusableKey);
        };
        let Some(Value::Array(listed)) = set.remove("keys") else {
            return Err(Refused::UnusableKey);
        };
        if listed.len() > limits.most_keys() {
            return Err(Refused::UnusableKey);
        }
        let kept: Vec<Value> = listed
            .into_iter()
            .filter(|key| {
                key.get(ENDORSEMENTS)
                    .and_then(Value::as_array)
                    .is_some_and(|named| named.iter().any(|one| one.as_str() == Some(channel)))
            })
            .collect();
        let written = serde_json::json!({ "keys": kept }).to_string();
        Ok(JwkSet::read(written.as_bytes())?)
    }

    /// The token the delivery `headers` carries, where one of `keys`, those
    /// [`endorsed`](Self::endorsed) for the channel the activity names,
    /// signed it, as `verifier` checks the signature, and it says what the
    /// [`rules`](Self::rules) for the bot `app_id` ask, at the time `clock`
    /// tells once the signature holds.
    ///
    /// The proof is `Presented`. Its id is written as every ID token's is,
    /// but it is no delivery's id: the Bot Connector sends one token with
    /// every activity while it lasts, about an hour, so
    /// [`IdToken::once`] would refuse every activity after the first. A
    /// replay is told by the activity's own `id`, which its body names.
    /// Its [`SERVICE_URL`] claim, read with [`IdToken::claim`], is the
    /// service the activity is answered through.
    ///
    /// # Errors
    ///
    /// [`Refused::Missing`] or [`Refused::Repeated`] where the delivery
    /// carries no `Authorization` or more than one,
    /// [`Refused::Malformed`] where it carries no bearer token, and then as
    /// [`Rules::check`] refuses the token.
    pub fn verify(
        self,
        verifier: &impl Verifier,
        headers: &Headers,
        app_id: &str,
        keys: &JwkSet,
        clock: &impl Clock,
    ) -> impl Future<Output = Result<IdToken, Refused>> + Send {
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
    ) -> Result<IdToken, Refused> {
        let token = bearer(headers)?;
        let rules = self.rules(app_id);
        rules.check(verifier, token.expose(), keys, clock).await
    }
}

#[cfg(test)]
mod tests;
