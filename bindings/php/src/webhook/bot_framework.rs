//! The token Microsoft's Bot Framework sends with each activity a channel
//! posts to a bot, checked under the framework's rules for the bot.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::webhook as bridge;
use serde_json::json;

use super::{IdToken, Jwks, received, refusal};
use crate::{failure, time};

/// The clouds of the Bot Framework, as every language names them.
const CLOUDS: [&str; 2] = ["public", "us_government"];

/// A bot of the Bot Framework, by its app id, registered in one of its
/// clouds.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\BotFramework")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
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
    /// A `ValueError` where `cloud` names neither.
    pub fn __construct(app_id: String, cloud: Option<String>) -> PhpResult<Self> {
        let cloud = cloud.unwrap_or_else(|| "public".to_owned());
        if !CLOUDS.contains(&cloud.as_str()) {
            return Err(failure::value_error(
                "the Bot Framework's clouds are public and us_government",
            ));
        }
        Ok(Self { app_id, cloud })
    }

    /// The token the activity whose headers are `headers` carries, where
    /// one of `keys`, the framework's set as it publishes it, endorsed for
    /// `channel`, such as `msteams`, signed it, and it keeps to the rules of
    /// the cloud for the bot at the time `clock`, a `Lunarlight\Clock\Clock`
    /// or a PSR-20 `ClockInterface`, tells: PHP's own, where it is left out.
    /// Its `serviceUrl` claim names the service the activity is answered
    /// through, which the activity names too, and the caller holds the one
    /// to the other.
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
    ) -> PhpResult<IdToken> {
        let headers = received(headers)?;
        let now = time::told(clock)?;
        let request = json!({
            "headers": headers,
            "jwks": keys.0,
            "cloud": self.cloud,
            "app_id": self.app_id,
            "channel": channel,
            "now": now.to_string(),
        });
        bridge::check_bot_framework(&request.to_string())
            .map(IdToken)
            .map_err(|failure| refusal(&failure))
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
