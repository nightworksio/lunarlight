//! The Bot Framework's clouds: where a Teams bot signs in, where it posts,
//! and who vouches for what Teams posts to it.

use lunarlight_http::Request;
use lunarlight_oauth::vendors::microsoft::{self, Tenant, default_scope};
use lunarlight_oauth::{Client, Grant};
use lunarlight_secret::Secret;

/// The most bytes of a Teams bot's message, counted as UTF-16: 80 KB, read
/// as thousands of bytes, the size Microsoft says is delivered within its
/// approximate 100 KB
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/format-your-bot-messages>,
/// "Message size limits"). The request's body is measured, as it is sent.
pub const MOST_TEAMS_BOT_BYTES: usize = 80_000;

/// The Microsoft cloud a Teams bot is registered in. Each names the hosts
/// its bot signs in at and posts through, and those that vouch for what
/// Teams posts to it, as Microsoft's documentation gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Cloud {
    /// Microsoft's public cloud.
    #[default]
    Public,
    /// Office 365 GCC High, on Azure Government.
    UsGovernment,
    /// The Department of Defense's environment, on Azure Government.
    UsGovernmentDod,
}

impl Cloud {
    /// Every cloud, in the order they are declared.
    pub const ALL: [Self; 3] = [Self::Public, Self::UsGovernment, Self::UsGovernmentDod];

    /// The cloud's name, in `snake_case`, as `lunarlight-oauth` names the
    /// Microsoft cloud it signs in at.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.signs_in_at().name()
    }

    /// The Microsoft cloud its bots sign in at.
    #[must_use]
    pub const fn signs_in_at(self) -> microsoft::Cloud {
        match self {
            Self::Public => microsoft::Cloud::Public,
            Self::UsGovernment => microsoft::Cloud::UsGovernment,
            Self::UsGovernmentDod => microsoft::Cloud::UsGovernmentDod,
        }
    }

    /// The tenant a bot registered for every tenant signs in under: the
    /// Bot Framework's own. Microsoft registers a new bot for its own
    /// tenant alone, and bots registered for every tenant before 31 July
    /// 2025 keep working
    /// (<https://learn.microsoft.com/en-us/azure/bot-service/bot-service-quickstart-registration?view=azure-bot-service-4.0>).
    ///
    /// The public cloud's is from
    /// <https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication?view=azure-bot-service-4.0>
    /// ("Step 1: Request an access token"), and Azure Government's from
    /// <https://learn.microsoft.com/en-us/azure/bot-service/how-to-deploy-gov-cloud-high?view=azure-bot-service-4.0>.
    #[must_use]
    pub const fn tenant(self) -> &'static str {
        match self {
            Self::Public => "botframework.com",
            Self::UsGovernment | Self::UsGovernmentDod => "MicrosoftServices.onmicrosoft.us",
        }
    }

    /// The resource a bot's token is for, which its scope names (the same
    /// pages, `ToChannelFromBotOAuthScope`).
    #[must_use]
    pub const fn resource(self) -> &'static str {
        match self {
            Self::Public => "https://api.botframework.com",
            Self::UsGovernment | Self::UsGovernmentDod => "https://api.botframework.us",
        }
    }

    /// The service URL a bot posts through where no activity from Teams
    /// named another, without a `/` at its end
    /// (<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/conversations/send-proactive-messages>,
    /// "Create the conversation").
    #[must_use]
    pub const fn service(self) -> &'static str {
        match self {
            Self::Public => "https://smba.trafficmanager.net/teams",
            Self::UsGovernment => "https://smba.infra.gov.teams.microsoft.us/teams",
            Self::UsGovernmentDod => "https://smba.infra.dod.teams.microsoft.us/teams",
        }
    }

    /// The address of the Bot Framework's metadata document, which names
    /// the keys that sign each token vouching for what Teams posts to a
    /// bot (the authentication page, "Authenticate requests from the Bot
    /// Connector service to your bot", step 2; the GCC High page,
    /// `ToBotFromChannelOpenIdMetadataUrl`).
    #[must_use]
    pub const fn openid(self) -> &'static str {
        match self {
            Self::Public => "https://login.botframework.com/v1/.well-known/openidconfiguration",
            Self::UsGovernment | Self::UsGovernmentDod => {
                "https://login.botframework.azure.us/v1/.well-known/openidconfiguration"
            }
        }
    }

    /// The issuer each such token names (the same pages, step 4;
    /// `ToBotFromChannelTokenIssuer`).
    #[must_use]
    pub const fn issuer(self) -> &'static str {
        self.resource()
    }

    /// The request that signs the bot `app_id` in with its client secret
    /// `secret`, under `tenant`, its own, where it is registered for its
    /// own tenant alone, or the Bot Framework's [`tenant`](Self::tenant)
    /// where it is given none: the client credentials grant for its
    /// resource's `.default` scope, its body sealed. The answer is read by
    /// [`Token::read`](lunarlight_oauth::Token::read), and its access token
    /// is the one [`Target::teams_bot`](crate::Target::teams_bot) is given.
    ///
    /// # Errors
    ///
    /// Where `lunarlight-oauth` cannot write the request: an `app_id` or a
    /// `secret` that is empty.
    pub fn sign_in(
        self,
        app_id: &str,
        secret: Secret<String>,
        tenant: Option<&Tenant>,
    ) -> Result<Request, lunarlight_oauth::Error> {
        let framework;
        let tenant = if let Some(tenant) = tenant {
            tenant
        } else {
            framework = Tenant::new(self.tenant())?;
            &framework
        };
        Grant::client_credentials()
            .scope(&default_scope(self.resource()))
            .request(
                &self.signs_in_at().token_url(tenant),
                &Client::post(app_id, secret),
            )
    }
}

#[cfg(test)]
mod tests;
