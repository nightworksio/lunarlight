//! An ID token, or a bearer token, checked against the rules a caller
//! states.

use lunarlight_bridge::{Failure as Failed, openid};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::openid::{
    Failure, Guest, GuestIdToken, IdToken, Refusal, Rules, Screened,
};
use crate::bindings::exports::nightworksio::lunarlight::secret::SecretBorrow;
use crate::crossing::{Answer, Request, answered, kind, quiet};

impl From<Failed> for Failure {
    fn from(failure: Failed) -> Self {
        let detail = &failure.detail;
        let about = detail.get("what").or_else(|| detail.get("timing")).cloned();
        Self {
            kind: kind(&failure, about, Refusal::Other),
            said: crate::said::of(&failure),
            message: failure.message,
        }
    }
}

/// An ID token that was checked.
pub struct Checked(pub(crate) openid::IdToken);

/// `token` as a handle.
pub(crate) fn token(token: openid::IdToken) -> IdToken {
    IdToken::new(Checked(token))
}

impl Checked {
    /// What the token says under `name`.
    ///
    /// # Errors
    ///
    /// As [`answered`], where it says no `T` there.
    fn said<T: DeserializeOwned>(&self, name: &str) -> Result<T, Failed> {
        Answer::of(&self.0.said())?.field(name)
    }
}

impl GuestIdToken for Checked {
    fn issuer(&self) -> Result<String, Failure> {
        Ok(self.said("issuer")?)
    }

    fn subject(&self) -> Result<Option<String>, Failure> {
        Ok(self.said("subject")?)
    }

    fn claim(&self, name: String) -> Option<String> {
        self.0.claim(&name)
    }

    fn id(&self) -> String {
        self.0.id()
    }

    fn until(&self) -> String {
        self.0.until()
    }
}

/// A token and the rules it is held to, as the bridge reads them.
#[derive(serde::Serialize)]
struct Presented<'a> {
    #[serde(rename = "token")]
    lent: SecretBorrow<'a>,
    #[serde(flatten)]
    rules: Rules<'a>,
}

/// The issuer's keys `jwks`, whole: a request is written without what holds
/// nothing, and which of a key's members do is the engine's to judge. They
/// come from the network, so they are read no deeper than JSON is.
pub(crate) fn published(jwks: &str) -> Result<Value, Failed> {
    serde_json::from_str(jwks)
        .map_err(|_| Failed::new(Failed::REQUEST, "the issuer's keys are not JSON"))
}

impl Guest for Component {
    type IdToken = Checked;

    fn check(
        presented: SecretBorrow<'_>,
        jwks: String,
        rules: Rules<'_>,
    ) -> Result<IdToken, Failure> {
        let request = Request::of(&Presented {
            lent: presented,
            rules,
        })?;
        let request = request.with("jwks", published(&jwks)?);
        Ok(token(openid::check(&request.text(), &request.secrets())?))
    }

    fn screen(presented: SecretBorrow<'_>, rules: Rules<'_>) -> Result<Screened, Failure> {
        let request = Request::of(&Presented {
            lent: presented,
            rules,
        })?;
        let screened = openid::screen(&request.text(), &request.secrets())?;
        Ok(answered(&screened)?)
    }

    fn is_algorithm(name: String) -> bool {
        quiet();
        openid::is_algorithm(&name)
    }
}
