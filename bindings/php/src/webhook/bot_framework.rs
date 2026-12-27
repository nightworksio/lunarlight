//! The token Microsoft's Bot Framework sends with each activity a channel
//! posts to a bot, checked under the framework's rules for the bot.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::webhook as bridge;
use serde_json::json;

use super::endorsement::Named;
use super::{Endorsement, IdToken, Jwks, received, refusal};
use crate::bridged::Lent;
use crate::{bridged, failure, time};

/// A bot of the Bot Framework, by its app id, registered in one of its
/// clouds.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\BotFramework")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct BotFramework {
    app_id: String,
    cloud: String,
}

#[php_impl]
impl BotFramework {
    /// The bot `app_id`, registered in `cloud`: `public`, Microsoft's public
    /// cloud, where it is left out, or `us_government`, Azure Government.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `cloud` names neither, in the engine's words.
    pub fn __construct(app_id: String, cloud: Option<String>) -> Result<Self, PhpException> {
        let cloud = cloud.unwrap_or_else(|| "public".to_owned());
        bridge::bot_framework_cloud(&cloud).map_err(|failure| failure::refused(&failure))?;
        Ok(Self { app_id, cloud })
    }

    /// The token the activity whose headers are `headers` carries, where
    /// one of `keys`, the framework's set as it publishes it, endorsed for
    /// `channel`, such as `msteams`, signed it, and it keeps to the rules of
    /// the cloud for the bot at the time `clock`, a `Lunarlight\Clock\Clock`
    /// or a PSR-20 `ClockInterface`, tells: PHP's own, where it is left out.
    /// Its `serviceurl` claim, in lower case as the Bot Connector writes it,
    /// names the service the activity is answered through, which the
    /// activity names too, as its `serviceUrl`, and the caller holds the one
    /// to the other.
    ///
    /// The proof is `Presented`. Its id is written as every ID token's is,
    /// but it is no delivery's id: the Bot Connector sends one token with
    /// every activity while it lasts, about an hour, so `once` would refuse
    /// every activity after the first. One the Connector sends again is told
    /// by the activity's own `id`. That refuses no replay: nothing signs the
    /// body, so whoever has seen the token writes any `id` they like for as
    /// long as it lasts.
    ///
    /// # Errors
    ///
    /// A `Refused`, of why the token is refused; a `TypeError` where `clock`
    /// is neither or its `now()` answers no date; and what its `now()`
    /// throws, as it is.
    #[php(sensitive(headers))]
    pub fn verify(
        &self,
        headers: &ZendHashTable,
        keys: &Jwks,
        channel: &str,
        clock: Option<&Zval>,
    ) -> Result<IdToken, PhpException> {
        // The bearer token of its `Authorization` header is lent to the
        // bridge as a secret, beside the request.
        let mut lent = Lent::default();
        let headers = received(headers, &mut lent)?;
        let now = time::told(clock)?;
        let request = json!({
            "headers": headers,
            "jwks": keys.0,
            "cloud": self.cloud,
            "app_id": self.app_id,
            "channel": channel,
            "now": now.to_string(),
        });
        bridge::check_bot_framework(&request.to_string(), &lent.all())
            .map(IdToken)
            .map_err(|failure| refusal(&failure))
    }

    /// The keys of `keys`, the framework's set as it publishes it, endorsed
    /// for `channel`, such as `msteams`, and the ids of those it publishes
    /// for other channels alone: a token that names one of them is refused
    /// as one that names no key the set publishes is, and `passesOver`
    /// tells the two apart.
    ///
    /// # Errors
    ///
    /// A `Refused` of the reason `unusable_key` where the set is not one,
    /// as `verify` refuses it.
    pub fn endorsement(keys: &Jwks, channel: &str) -> Result<Endorsement, PhpException> {
        let named = bridge::bot_framework_endorsement(&keys.1, channel)
            .map_err(|failure| refusal(&failure))?;
        bridged::typed::<Named>(named.as_bytes()).map(Endorsement::from)
    }

    /// The bot's app id, which each of its tokens is issued for.
    #[php(getter)]
    pub fn get_app_id(&self) -> String {
        self.app_id.clone()
    }

    /// The cloud it is registered in, `public` or `us_government`.
    #[php(getter)]
    pub fn get_cloud(&self) -> String {
        self.cloud.clone()
    }
}
