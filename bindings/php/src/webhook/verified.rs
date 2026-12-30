//! A delivery that is its vendor's, and accepting it once.

use std::sync::Mutex;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendObject, Zval};
use ext_php_rs::zend::ExecutorGlobals;
use jiff::Timestamp;
use lunarlight_webhook::{Refused as Engine, SeenError};

use super::refused::unkept;
use super::{Proof, Seen, refusal};
use crate::openid::{IdToken, at_once};
use crate::{failure, time};

/// A delivery that is its vendor's.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\Verified")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Verified(lunarlight_webhook::Verified);

impl Verified {
    /// `verified`, as the crate checked it.
    pub(super) fn new(verified: lunarlight_webhook::Verified) -> Self {
        Self(verified)
    }
}

#[php_impl]
impl Verified {
    /// The delivery `token` is, `Presented` under `openid` with its id and
    /// `until`, which `once` takes once as it takes any other.
    pub fn of_token(token: &IdToken) -> Self {
        Self::new(lunarlight_webhook::Verified::from(&token.0))
    }

    /// The name of the scheme it was checked under: a vendor's of the
    /// catalogue, the header of a scheme made here, or `openid` for a token.
    ///
    /// A reader that takes deliveries from one service alone asks it: a
    /// delivery whose proof was presented names no id, and nothing else
    /// tells one service's credential from another's. The engine names it,
    /// as it names it in every language.
    #[php(getter)]
    pub fn get_scheme(&self) -> String {
        self.0.scheme().to_owned()
    }

    /// What the vendor proved.
    ///
    /// # Errors
    ///
    /// An `Error` where the crate names a proof PHP has no case for, which
    /// no build of its own crate does.
    #[php(getter)]
    pub fn get_proof(&self) -> Result<Proof, PhpException> {
        failure::cased(self.0.proof().name())
    }

    /// Which delivery it is, with its vendor's name in front. Nothing where
    /// nothing was signed.
    #[php(getter)]
    pub fn get_id(&self) -> Option<String> {
        self.0.id().map(str::to_owned)
    }

    /// Until when its signed time is accepted, which a store remembers it
    /// for at least. Nothing where no time was signed.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_until(&self) -> Result<Option<Zval>, PhpException> {
        self.0.until().map(time::date).transpose()
    }

    /// The id of the key that held, where the key has one. An application
    /// that takes one vendor's deliveries for several of its accounts tells
    /// them apart by it.
    #[php(getter)]
    pub fn get_key(&self) -> Option<String> {
        self.0.key().map(str::to_owned)
    }

    /// The SHA-256 of the body it was checked with, in lower-case hex, and
    /// nothing for a token, which covers no body. A reader holds the bytes
    /// it reads to it, so that what it reads is what was checked.
    #[php(getter)]
    pub fn get_digest(&self) -> Option<String> {
        self.0.digest().map(str::to_owned)
    }

    /// The delivery, unless `seen` was told of it before. It is remembered
    /// until `until`, and never for less long than its signed time is
    /// accepted.
    ///
    /// `seen` answers what the crate asks of it on the thread of the
    /// request.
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
        store.through(|relay| at_once(verified.clone().once(relay, asked), refusal))?;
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
        store.through(|relay| {
            at_once(self.0.release(relay), |reason| {
                refusal(Engine::Unkept { reason })
            })
        })
    }
}

/// What the crate asked of the store.
enum Asked {
    /// To remember `id` until `until`, and say whether it was new.
    Insert { id: String, until: Timestamp },
    /// To forget `id`.
    Release { id: String },
}

/// The store as the crate asks one, which PHP's is not, since a PHP value
/// is not `Sync`: it notes what the crate asked, and answers what the
/// application's store answered to it, once it was asked. The crate asks a
/// store once in each call, so a call is made twice: once to learn what it
/// asks, which is then put to the application's store on the thread of the
/// request, and once with the answer.
#[derive(Default)]
struct Relay {
    asked: Mutex<Option<Asked>>,
    /// What the application's store answered: whether the id was new, and
    /// `true` once it forgot one. Nothing before it was asked.
    answer: Option<Result<bool, SeenError>>,
}

impl Relay {
    /// Notes that the crate asked `asked`.
    fn note(&self, asked: Asked) {
        if let Ok(mut noted) = self.asked.lock() {
            *noted = Some(asked);
        }
    }

    /// What the application's store answered, or, before it was asked, that
    /// it did not answer.
    fn answered(&self) -> Result<bool, SeenError> {
        self.answer.clone().unwrap_or_else(|| Err(unanswered()))
    }
}

impl lunarlight_webhook::Seen for Relay {
    fn insert(
        &self,
        id: &str,
        until: Timestamp,
    ) -> impl Future<Output = Result<bool, SeenError>> + Send {
        self.note(Asked::Insert {
            id: id.to_owned(),
            until,
        });
        std::future::ready(self.answered())
    }

    fn release(&self, id: &str) -> impl Future<Output = Result<(), SeenError>> + Send {
        self.note(Asked::Release { id: id.to_owned() });
        std::future::ready(self.answered().map(drop))
    }
}

/// That the application's store failed, as the crate is told it: a store
/// that answers no boolean, or whose method cannot be called. What a store
/// says of its failure is never quoted, as it can name what it connects
/// with.
fn unanswered() -> SeenError {
    SeenError::new("the store did not answer")
}

/// The application's store, as the crate asks one.
struct Store<'a> {
    seen: &'a ZendObject,
    /// The instant the caller asked a delivery to be remembered until, and
    /// the date it gave it as, which the store is handed where that is the
    /// instant asked of it. Nothing where the delivery is released.
    asked: Option<(Timestamp, Zval)>,
}

impl Store<'_> {
    /// What `call`, which asks the crate through the relay it is handed,
    /// answers once the store answered what the crate asks of it. Where the
    /// crate asks nothing, as of a delivery that names no id, the first
    /// call's answer is the answer.
    ///
    /// # Errors
    ///
    /// The `Refused` the call answers, and that of a store that threw.
    fn through<T>(
        &self,
        call: impl Fn(&Relay) -> Result<T, PhpException>,
    ) -> Result<T, PhpException> {
        let asking = Relay::default();
        let first = call(&asking);
        let asked = asking.asked.into_inner().ok().flatten();
        let Some(asked) = asked else {
            return first;
        };
        let answered = Relay {
            answer: Some(self.answer(&asked)?),
            ..Relay::default()
        };
        call(&answered)
    }

    /// The store's answer to `asked`: whether it was not told of the
    /// delivery before, or, of a release, that it forgot it. A store that
    /// answers no boolean failed, and the crate is told so.
    ///
    /// # Errors
    ///
    /// A `Refused` of a store that threw, which says what of it to keep: an
    /// exception of a store may quote the address it connects with.
    fn answer(&self, asked: &Asked) -> Result<Result<bool, SeenError>, PhpException> {
        let answered = match asked {
            Asked::Release { id } => {
                let released = self.seen.try_call_method("release", vec![&id.as_str()]);
                released.ok().map(|_| true)
            }
            Asked::Insert { id, until } => {
                // The date the caller gave where it is the instant asked,
                // and one made for a later instant otherwise. A store is
                // asked nothing of an instant it cannot be handed, and the
                // crate is told it failed.
                let until = match &self.asked {
                    Some((asked, given)) if until == asked => Some(given.shallow_clone()),
                    _ => time::date(*until).ok(),
                };
                let answered = until.and_then(|until| {
                    let id = id.as_str();
                    self.seen.try_call_method("insert", vec![&id, &until]).ok()
                });
                answered.and_then(|answer| answer.bool())
            }
        };
        if let Some(thrown) = ExecutorGlobals::take_exception() {
            return Err(unkept(&thrown)?.thrown());
        }
        Ok(answered.ok_or_else(unanswered))
    }
}
