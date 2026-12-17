//! A delivery that is its vendor's, and accepting it once.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendObject, Zval};
use ext_php_rs::zend::ExecutorGlobals;
use jiff::Timestamp;
use lunarlight_bridge::Step;
use lunarlight_bridge::webhook as bridge;
use serde_json::{Value, json};

use super::refused::unkept;
use super::{Proof, Seen, refusal};
use crate::{bridged, failure, time};

/// A delivery that is its vendor's.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\Verified")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Verified(bridge::Verified);

impl Verified {
    /// `verified`, as the bridge checked it.
    pub(super) fn new(verified: bridge::Verified) -> Self {
        Self(verified)
    }

    /// What the bridge says was proven: `scheme`, `proof`, `id` and
    /// `until`.
    fn proven(&self, name: &str) -> Result<Option<String>, PhpException> {
        let proven = bridged::read(&self.0.proven())?;
        Ok(proven.get(name).and_then(Value::as_str).map(str::to_owned))
    }
}

#[php_impl]
impl Verified {
    /// The name of the scheme it was checked under: a vendor's of the
    /// catalogue, the header of a scheme made here, or `openid` for a token.
    ///
    /// A reader that takes deliveries from one service alone asks it: a
    /// delivery whose proof was presented names no id, and nothing else
    /// tells one service's credential from another's. The engine names it,
    /// as it names it in every language.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON of the shape it writes.
    #[php(getter)]
    pub fn get_scheme(&self) -> Result<String, PhpException> {
        Ok(self.proven("scheme")?.unwrap_or_default())
    }

    /// What the vendor proved.
    ///
    /// # Errors
    ///
    /// An `Error` where the bridge names a proof there is none of, which it
    /// never does, so it is made before it is known to be needed, as a
    /// closure for it would be code no proof runs.
    #[php(getter)]
    pub fn get_proof(&self) -> Result<Proof, PhpException> {
        let proof = self.proven("proof")?.unwrap_or_default();
        let unread = failure::failed("the bridge's proof cannot be read", &proof);
        Proof::try_from(proof.as_str()).or(Err(unread))
    }

    /// Which delivery it is, with its vendor's name in front. Nothing where
    /// nothing was signed.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON of the shape it writes.
    #[php(getter)]
    pub fn get_id(&self) -> Result<Option<String>, PhpException> {
        self.proven("id")
    }

    /// Until when its signed time is accepted, which a store remembers it
    /// for at least. Nothing where no time was signed.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date, and an `Error` where the
    /// bridge's time cannot be read, which it always can: that one is made
    /// before it is known to be needed, as a closure for it would be code no
    /// time runs.
    #[php(getter)]
    pub fn get_until(&self) -> Result<Option<Zval>, PhpException> {
        self.proven("until")?
            .map(|until| {
                let unread = failure::failed("the bridge's time cannot be read", &until);
                let until: Timestamp = until.parse().or(Err(unread))?;
                time::date(until)
            })
            .transpose()
    }

    /// The delivery, unless `seen` was told of it before. It is remembered
    /// until `until`, and never for less long than its signed time is
    /// accepted.
    ///
    /// The bridge asks the store through its question loop, and `seen`
    /// answers each question on the thread of the request.
    ///
    /// # Errors
    ///
    /// A `Refused` where the delivery was accepted before, where
    /// nothing says which delivery it is, and where the store does not
    /// answer.
    pub fn once<'a>(
        self_: &'a ZendClassObject<Verified>,
        seen: Seen<'_>,
        until: &Zval,
    ) -> Result<&'a ZendClassObject<Verified>, PhpException> {
        let verified = self_.try_borrow()?.0.clone();
        let asked = time::instant(Some(until))?;
        let given = failure::call("DateTimeImmutable::createFromInterface", vec![until])?;
        let store = Store {
            seen: seen.0,
            asked: Some((asked, given)),
        };
        store.through(verified.once(&asked.to_string()))?;
        Ok(self_)
    }

    /// Forgets the delivery in `seen`, which `once` remembered, so that its
    /// sender's next attempt is accepted: for a delivery whose handling
    /// failed before anything it did was kept. A delivery that names no id
    /// was never remembered, and `seen` is asked nothing.
    ///
    /// # Errors
    ///
    /// A `Refused` of the reason `unkept` where the store does not answer:
    /// the delivery may still be remembered.
    pub fn release(&self, seen: Seen<'_>) -> Result<(), PhpException> {
        let store = Store {
            seen: seen.0,
            asked: None,
        };
        store.through(self.0.release())
    }
}

/// The application's store, as the bridge asks one.
struct Store<'a> {
    seen: &'a ZendObject,
    /// The instant the caller asked a delivery to be remembered until, and
    /// the date it gave it as, which the store is handed where that is the
    /// instant asked of it. Nothing where the delivery is released.
    asked: Option<(Timestamp, Zval)>,
}

impl Store<'_> {
    /// What `step` is done with, once the store answered each question the
    /// bridge asks it on the thread of the request.
    ///
    /// # Errors
    ///
    /// The `Refused` of the failure the step is done with, and of a store
    /// that threw.
    fn through<T>(&self, mut step: Step<T>) -> Result<T, PhpException> {
        loop {
            match step {
                Step::Done(done) => return done.map_err(|failure| refusal(&failure)),
                Step::Asks(task) => {
                    let answer = self.answer(task.question())?;
                    step = task.answer(&answer);
                }
            }
        }
    }

    /// The answer to `question`, `{ "port": "seen", "call": "insert", "id",
    /// "until" }`: whether the store was not told of the delivery before.
    /// A store that answers no boolean failed, and the bridge is told so.
    /// Of `{ "port": "seen", "call": "release", "id" }`, nothing, once the
    /// store forgot the delivery.
    ///
    /// # Errors
    ///
    /// A `Refused` of a store that threw, which says what of it to keep: an
    /// exception of a store may quote the address it connects with.
    fn answer(&self, question: &str) -> Result<String, PhpException> {
        let question = bridged::read(question)?;
        let id = question
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if question.get("call").and_then(Value::as_str) == Some("release") {
            let released = self.seen.try_call_method("release", vec![&id]);
            if let Some(thrown) = ExecutorGlobals::take_exception() {
                return Err(unkept(&thrown)?.thrown());
            }
            let answer = released.map_or(json!({ "error": "unkept" }), |_| json!({ "ok": null }));
            return Ok(answer.to_string());
        }
        // The date the caller gave where it is the instant asked, and one
        // made for a later instant otherwise. A store is asked nothing of
        // an instant it cannot be handed, and the bridge is told it failed.
        let until = question
            .get("until")
            .and_then(Value::as_str)
            .and_then(|until| until.parse::<Timestamp>().ok())
            .and_then(|until| match &self.asked {
                Some((asked, given)) if until == *asked => Some(given.shallow_clone()),
                _ => time::date(until).ok(),
            });
        let answered =
            until.and_then(|until| self.seen.try_call_method("insert", vec![&id, &until]).ok());
        if let Some(thrown) = ExecutorGlobals::take_exception() {
            return Err(unkept(&thrown)?.thrown());
        }
        let new = answered.and_then(|answer| answer.bool());
        Ok(new
            .map_or(json!({ "error": "unkept" }), |new| json!({ "ok": new }))
            .to_string())
    }
}
