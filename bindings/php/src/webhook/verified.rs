//! A delivery that is its vendor's, and accepting it once.

use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendObject, Zval};
use ext_php_rs::zend::ExecutorGlobals;
use jiff::Timestamp;
use lunarlight_bridge::Step;
use lunarlight_bridge::webhook as bridge;
use serde_json::{Value, json};

use super::{Proof, refusal, time};
use crate::{failure, json};

/// A delivery that is its vendor's.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\Verified")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Verified(bridge::Verified);

impl From<bridge::Verified> for Verified {
    fn from(verified: bridge::Verified) -> Self {
        Self(verified)
    }
}

impl Verified {
    /// What the bridge says was proven: `proof`, `id` and `until`.
    fn proven(&self, name: &str) -> PhpResult<Option<String>> {
        let proven = json::read(&self.0.proven())?;
        Ok(proven.get(name).and_then(Value::as_str).map(str::to_owned))
    }
}

#[php_impl]
impl Verified {
    /// What the vendor proved.
    ///
    /// # Errors
    ///
    /// An `Error` where the bridge names a proof there is none of, which it
    /// never does.
    #[php(getter)]
    pub fn get_proof(&self) -> PhpResult<Proof> {
        let proof = self.proven("proof")?.unwrap_or_default();
        Proof::try_from(proof.as_str())
            .map_err(|_| failure::failed("the bridge's proof cannot be read", proof))
    }

    /// Which delivery it is, with its vendor's name in front. Nothing where
    /// nothing was signed.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON of the shape it writes.
    #[php(getter)]
    pub fn get_id(&self) -> PhpResult<Option<String>> {
        self.proven("id")
    }

    /// Until when its signed time is accepted, which a store remembers it
    /// for at least. Nothing where no time was signed.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_until(&self) -> PhpResult<Option<Zval>> {
        self.proven("until")?
            .map(|until| {
                let until: Timestamp = until
                    .parse()
                    .map_err(|error| failure::failed("the bridge's time cannot be read", error))?;
                time::date(until)
            })
            .transpose()
    }

    /// The delivery, unless `seen` was told of it before. It is remembered
    /// until `until`, and never for less long than its signed time is
    /// accepted.
    ///
    /// The bridge asks the store through its question loop, and `seen`
    /// answers each question on the thread of the request, as the package
    /// asks it.
    ///
    /// # Errors
    ///
    /// The package's `Refused` where the delivery was accepted before, where
    /// nothing says which delivery it is, and where the store does not
    /// answer.
    pub fn once<'a>(
        self_: &'a ZendClassObject<Verified>,
        seen: &ZendObject,
        until: &Zval,
    ) -> PhpResult<&'a ZendClassObject<Verified>> {
        let verified = self_.try_borrow()?.0.clone();
        let asked = time::instant(Some(until))?;
        let given = failure::call("DateTimeImmutable::createFromInterface", vec![until])?;
        let store = Store { seen, asked, given };
        let mut step = verified.once(&asked.to_string());
        loop {
            match step {
                Step::Done(Ok(_)) => return Ok(self_),
                Step::Done(Err(failure)) => return Err(refusal(&failure)),
                Step::Asks(task) => {
                    let answer = store.answer(task.question())?;
                    step = task.answer(&answer);
                }
            }
        }
    }
}

/// The package's store, as the bridge asks one.
struct Store<'a> {
    seen: &'a ZendObject,
    /// The instant the caller asked for, and the date it gave it as, which
    /// the store is handed where that is the instant asked of it, as the
    /// package hands it.
    asked: Timestamp,
    given: Zval,
}

impl Store<'_> {
    /// The answer to `question`, `{ "port": "seen", "call": "insert", "id",
    /// "until" }`: whether the store was not told of the delivery before.
    /// A store that answers no boolean failed, and the bridge is told so.
    ///
    /// # Errors
    ///
    /// The package's `Refused` of a store that threw, which the package
    /// says what of to keep: an exception of a store may quote the address
    /// it connects with.
    fn answer(&self, question: &str) -> PhpResult<String> {
        let failed = json!({ "error": "unkept" }).to_string();
        let question = json::read(question)?;
        let id = question
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let until = question
            .get("until")
            .and_then(Value::as_str)
            .and_then(|until| until.parse::<Timestamp>().ok());
        let until = match until {
            Some(until) if until == self.asked => self.given.shallow_clone(),
            Some(until) => match time::date(until) {
                Ok(until) => until,
                Err(_) => return Ok(failed),
            },
            None => return Ok(failed),
        };
        let answered = self.seen.try_call_method("insert", vec![&id, &until]);
        if let Some(thrown) = ExecutorGlobals::take_exception() {
            let thrown = thrown.into_zval(false)?;
            let made = failure::call("Lunarlight\\Webhook\\Refused::unkept", vec![&thrown]);
            return Err(failure::thrown_or(made));
        }
        Ok(match answered.ok().and_then(|answer| answer.bool()) {
            Some(new) => json!({ "ok": new }).to_string(),
            None => failed,
        })
    }
}
