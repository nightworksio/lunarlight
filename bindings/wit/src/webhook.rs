//! A webhook's delivery, verified and signed, and the tokens of a push and
//! a sign-in.

use lunarlight_bridge::{Failure as Failed, Step, Task, webhook};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::secret::SecretBorrow;
use crate::bindings::exports::nightworksio::lunarlight::webhook::{
    Activity, Delivery, Endorsement, Failure, Guest, GuestIdToken, GuestInsertion, GuestRemoval,
    GuestVerified, IdToken, Insertion, Once, Proven, Pushed, Refusal, Release, Removal, Rules,
    Screened, Signing, SigningFailure, Unsigned, Verified,
};
use crate::crossing::{Answer, Request, answered, kind, ported, quiet};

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

refused!(SigningFailure, Unsigned);

/// A delivery that was verified.
pub struct Proved(webhook::Verified);

/// `verified` as a handle.
fn verified(verified: webhook::Verified) -> Verified {
    Verified::new(Proved(verified))
}

/// The field `name` of the question `task` asks, a text.
///
/// # Errors
///
/// As [`answered`], where the question says no text under `name`.
fn asked<T>(task: &Task<T>, name: &str) -> Result<String, Failed> {
    Answer::of(task.question())?.field(name)
}

/// A question to the store, whether it held the delivery before, and the
/// delivery's id and how long it is kept, read when it is asked.
pub struct Inserting {
    task: Task<webhook::Verified>,
    id: String,
    until: String,
}

/// The question `task` asks the store, read: one that cannot be read ends
/// the call as a fault of the component's.
fn inserting(task: Task<webhook::Verified>) -> Result<Inserting, Failed> {
    Ok(Inserting {
        id: asked(&task, "id")?,
        until: asked(&task, "until")?,
        task,
    })
}

/// What `step` of accepting a delivery once comes to.
fn once(step: Step<webhook::Verified>) -> Once {
    match step {
        Step::Done(done) => Once::Done(done.map(verified).map_err(Failure::from)),
        Step::Asks(task) => match inserting(task) {
            Ok(inserting) => Once::Asks(Insertion::new(inserting)),
            Err(failure) => Once::Done(Err(failure.into())),
        },
    }
}

impl GuestInsertion for Inserting {
    fn id(&self) -> String {
        self.id.clone()
    }

    fn until(&self) -> String {
        self.until.clone()
    }

    fn answer(insertion: Insertion, new: Result<bool, String>) -> Once {
        let task = insertion.into_inner::<Self>().task;
        once(task.answer(&ported(new)))
    }
}

/// A question to the store, to forget a delivery, and the delivery's id,
/// read when it is asked.
pub struct Removing {
    task: Task<()>,
    id: String,
}

/// What `step` of forgetting a delivery comes to.
fn release(step: Step<()>) -> Release {
    match step {
        Step::Done(done) => Release::Done(done.map_err(Failure::from)),
        Step::Asks(task) => match asked(&task, "id") {
            Ok(id) => Release::Asks(Removal::new(Removing { task, id })),
            Err(failure) => Release::Done(Err(failure.into())),
        },
    }
}

impl GuestRemoval for Removing {
    fn id(&self) -> String {
        self.id.clone()
    }

    fn answer(removal: Removal, forgotten: Result<(), String>) -> Release {
        let task = removal.into_inner::<Self>().task;
        release(task.answer(&ported(forgotten)))
    }
}

impl GuestVerified for Proved {
    fn proven(&self) -> Result<Proven, Failure> {
        Ok(answered(&self.0.proven())?)
    }

    fn once(&self, until: String) -> Once {
        once(self.0.once(&until))
    }

    fn release(&self) -> Release {
        release(self.0.release())
    }
}

/// An ID token that was checked.
pub struct Checked(webhook::IdToken);

/// `token` as a handle.
fn token(token: webhook::IdToken) -> IdToken {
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

    fn verified(&self) -> Verified {
        verified(self.0.verified())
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
fn published(jwks: &str) -> Result<Value, Failed> {
    serde_json::from_str(jwks)
        .map_err(|_| Failed::new(Failed::REQUEST, "the issuer's keys are not JSON"))
}

impl Guest for Component {
    type IdToken = Checked;
    type Insertion = Inserting;
    type Removal = Removing;
    type Verified = Proved;

    fn vendors() -> Result<Vec<String>, Failure> {
        quiet();
        Ok(answered(&webhook::vendors())?)
    }

    fn verify(delivery: Delivery<'_>, body: Vec<u8>) -> Result<Verified, Failure> {
        let request = Request::of(&delivery)?;
        Ok(verified(webhook::verify(
            &request.text(),
            &body,
            &request.secrets(),
        )?))
    }

    fn verify_token(pushed: Pushed<'_>) -> Result<Verified, Failure> {
        let request = Request::of(&pushed)?.with("jwks", published(&pushed.jwks)?);
        Ok(verified(webhook::verify_token(
            &request.text(),
            &request.secrets(),
        )?))
    }

    fn check_jwks(jwks: Vec<u8>) -> Result<(), Failure> {
        quiet();
        Ok(webhook::check_jwks(&jwks)?)
    }

    fn check_id_token(
        presented: SecretBorrow<'_>,
        jwks: String,
        rules: Rules<'_>,
    ) -> Result<IdToken, Failure> {
        let request = Request::of(&Presented {
            lent: presented,
            rules,
        })?;
        let request = request.with("jwks", published(&jwks)?);
        Ok(token(webhook::check_id_token(
            &request.text(),
            &request.secrets(),
        )?))
    }

    fn screen_id_token(presented: SecretBorrow<'_>, rules: Rules<'_>) -> Result<Screened, Failure> {
        let request = Request::of(&Presented {
            lent: presented,
            rules,
        })?;
        let screened = webhook::screen_id_token(&request.text(), &request.secrets())?;
        Ok(answered(&screened)?)
    }

    fn is_token_algorithm(name: String) -> bool {
        quiet();
        webhook::is_token_algorithm(&name)
    }

    fn check_bot_framework(activity: Activity<'_>) -> Result<IdToken, Failure> {
        let request = Request::of(&activity)?.with("jwks", published(&activity.jwks)?);
        let checked = webhook::check_bot_framework(&request.text(), &request.secrets())?;
        Ok(token(checked))
    }

    fn bot_framework_endorsement(jwks: Vec<u8>, channel: String) -> Result<Endorsement, Failure> {
        quiet();
        Ok(answered(&webhook::bot_framework_endorsement(
            &jwks, &channel,
        )?)?)
    }

    fn sign(signing: Signing<'_>, body: Vec<u8>) -> Result<Vec<(String, String)>, SigningFailure> {
        let mut request = Request::of(&signing)?;
        // The bridge reads a key's id beside the key.
        request.within("key", "key_id", "id");
        let headers = webhook::sign(&request.text(), &body, &request.secrets())?;
        Ok(answered(&headers)?)
    }
}
