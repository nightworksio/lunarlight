//! A webhook's delivery, verified and signed, the tokens of a push and of
//! a bot's activity, and an ID token taken once as a delivery is.

use lunarlight_bridge::{Failure as Failed, Step, Task, webhook};

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::openid::{IdToken, IdTokenBorrow};
use crate::bindings::exports::nightworksio::lunarlight::webhook::{
    Activity, Delivery, Endorsement, Failure, Guest, GuestInsertion, GuestRemoval, GuestVerified,
    Insertion, Once, Proven, Pushed, Refusal, Release, Removal, Signing, SigningFailure, Unsigned,
    Verified,
};
use crate::crossing::{Answer, Request, answered, kind, ported, quiet};
use crate::openid::{Checked, published, token};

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

impl Guest for Component {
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

    fn check_bot_framework(activity: Activity<'_>) -> Result<IdToken, Failure> {
        let request = Request::of(&activity)?.with("jwks", published(&activity.jwks)?);
        let checked = webhook::check_bot_framework(&request.text(), &request.secrets())?;
        Ok(token(checked))
    }

    fn id_token_verified(token: IdTokenBorrow<'_>) -> Verified {
        verified(token.get::<Checked>().0.verified())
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
