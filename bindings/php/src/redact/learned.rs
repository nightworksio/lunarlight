//! `Lunarlight\Redact\Learned`: values learned while the process runs, and
//! removed from then on, over the bridge's `Learned`.
//!
//! A redactor does not change, and a secret often becomes known only after
//! it was built: a token minted at run time, a secret read when it is first
//! needed. A `Learned` holds them as they come and hands out a redactor of
//! its rules and every value it holds, and a gate for them.
//!
//! It is told the time by the clock it was given, the extension's own or
//! PSR-20's, which an object of PHP's is and the engine cannot call: the
//! clock is asked before each call that may let a value go, and the bridge's
//! `Told` tells the engine that moment. Without a clock it lets nothing go.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendHashTable, Zval};
use jiff::Timestamp;
use lunarlight_bridge::Failure;
use lunarlight_bridge::redact as bridge;
use lunarlight_bridge::secret::Secret as Lent;
use lunarlight_secret::Segment;
use serde_json::{Value, json};

use super::rules::{not_text, written};
use super::{Gate, Keys, Redactor, invalid};
use crate::failure::refused;
use crate::secret::{Secret, SecretText};
use crate::time;

/// Every value learned while the process runs. A dump shows the fewest
/// characters it removes a value of, how many values are many and whether
/// it is told the time, and none of the values.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Learned")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Learned {
    engine: bridge::Learned,
    /// What the redactors it hands out write in place of what they remove.
    marker: String,
    /// The fewest characters of a value it removes, as it was given.
    shortest: i64,
    /// The clock it is told the time by, where it was given one.
    clock: Option<Zval>,
    /// The moment its clock told last, which the engine reads.
    told: bridge::Told,
}

#[php_impl]
impl Learned {
    /// How long after its expiry a value is still held, in seconds, for a
    /// clock that runs behind the one that set it.
    const MARGIN: i64 = 600;

    /// How long a value of no known expiry, known only by its sending, is
    /// held after it was last sent, in seconds.
    const RETAINED: i64 = 86_400;

    /// How many values are many unless the caller says otherwise.
    const MANY_VALUES: i64 = 4096;

    /// Values learned for a redactor of the rules given, as a `Redactor` is
    /// made of them, none of them yet, each left alone where it is shorter
    /// than `shortest` characters: a short value stands for every place its
    /// characters are. It lets go of no value until it is given a clock.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `shortest` is below 1, an `InvalidRule` where a
    /// shape cannot be made, and a `TypeError` as `Redactor`'s constructor
    /// throws one. A marker no redactor can have is refused when a redactor
    /// is asked for, as the engine refuses it.
    #[php(
        defaults(marker = bridge::MARKER, named_known = false),
        sensitive(known, handed)
    )]
    pub fn __construct(
        shortest: i64,
        marker: String,
        keys: Option<&Keys>,
        shapes: Option<&ZendHashTable>,
        known: Option<&ZendHashTable>,
        named_known: bool,
        references: Option<&Keys>,
        handed: Option<&ZendHashTable>,
    ) -> PhpResult<Self> {
        let (rules, lent) = written(
            &marker,
            keys,
            shapes,
            known,
            named_known,
            references,
            handed,
        )?;
        let engine =
            bridge::Learned::new(&rules, count(shortest), &lent.all()).map_err(|failure| {
                match failure.kind {
                    Failure::REQUEST => refused(&failure),
                    _ => invalid(failure),
                }
            })?;
        Ok(Self {
            engine,
            marker,
            shortest,
            clock: None,
            told: bridge::Told::new(),
        })
    }

    /// What a dump shows of it, and none of the values it holds.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> PhpResult<ZBox<ZendHashTable>> {
        let mut shown = ZendHashTable::new();
        shown.insert("shortest", self.shortest)?;
        shown.insert("many", self.many())?;
        shown.insert("timed", self.clock.is_some())?;
        Ok(shown)
    }

    /// It, letting go of a value by `clock`, a `Lunarlight\Clock\Clock` or
    /// a PSR-20 `ClockInterface`, once it can no longer be valid: `MARGIN`
    /// after its expiry where it has one, and `RETAINED` after it was last
    /// sent where it was only sent.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `clock` is neither, and what its `now()` throws.
    pub fn timed<'a>(
        self_: &'a ZendClassObject<Learned>,
        clock: &Zval,
    ) -> PhpResult<&'a ZendClassObject<Learned>> {
        // A clock that is none is refused when it is handed over, not at
        // the first value it would let go.
        time::told(Some(clock))?;
        let mut learned = self_.try_borrow_mut()?;
        learned.engine = learned.engine.told(&learned.told);
        learned.clock = Some(clock.shallow_clone());
        Ok(self_)
    }

    /// It, holding a value `seconds` past its expiry.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `seconds` is no length of time.
    pub fn margin(
        self_: &ZendClassObject<Learned>,
        seconds: f64,
    ) -> PhpResult<&ZendClassObject<Learned>> {
        let mut learned = self_.try_borrow_mut()?;
        learned.engine = learned
            .engine
            .margin(seconds)
            .map_err(|failure| refused(&failure))?;
        Ok(self_)
    }

    /// It, holding a value that was only sent for `seconds` after it was
    /// last sent.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `seconds` is no length of time.
    pub fn retained(
        self_: &ZendClassObject<Learned>,
        seconds: f64,
    ) -> PhpResult<&ZendClassObject<Learned>> {
        let mut learned = self_.try_borrow_mut()?;
        learned.engine = learned
            .engine
            .retained(seconds)
            .map_err(|failure| refused(&failure))?;
        Ok(self_)
    }

    /// It, taking `many` values for many.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `many` is below 1.
    pub fn crowded_past(
        self_: &ZendClassObject<Learned>,
        many: i64,
    ) -> PhpResult<&ZendClassObject<Learned>> {
        let mut learned = self_.try_borrow_mut()?;
        learned.engine = learned
            .engine
            .crowded_past(count(many))
            .map_err(|failure| refused(&failure))?;
        Ok(self_)
    }

    /// It, removing each value in every `Spelling` as well as as it is.
    ///
    /// # Errors
    ///
    /// None but one PHP makes of a borrow it cannot give.
    pub fn spelled(self_: &ZendClassObject<Learned>) -> PhpResult<&ZendClassObject<Learned>> {
        let mut learned = self_.try_borrow_mut()?;
        learned.engine = learned.engine.spelled();
        Ok(self_)
    }

    /// `secret` held for as long as the process runs, and each line of a
    /// value that spans lines on its own as well. A secret that carries when
    /// it expires is held as `keepUntil()` holds it.
    ///
    /// # Errors
    ///
    /// A `TypeError` where its value is not UTF-8, and what the clock
    /// throws.
    #[php(sensitive(secret))]
    pub fn keep(&self, secret: &Secret) -> PhpResult<()> {
        self.tell()?;
        self.engine.keep(&handed(secret)).map_err(unread)
    }

    /// `secret`, which expires at `expires`, held until it can no longer be
    /// valid, and each of its lines as well. Without a clock it is held for
    /// as long as the process runs.
    ///
    /// # Errors
    ///
    /// A `TypeError` where its value is not UTF-8 or `expires` is no date,
    /// and what the clock throws.
    #[php(sensitive(secret))]
    pub fn keep_until(&self, secret: &Secret, expires: &Zval) -> PhpResult<()> {
        let expires = millis(time::given(expires)?);
        self.tell()?;
        self.engine
            .keep_until(&handed(secret), expires)
            .map_err(unread)
    }

    /// Every secret `text` carries held until it can no longer be valid: a
    /// URL or a header as it was sent, which may carry a value that was
    /// minted for it. One whose expiry is known is held as `keepUntil()`
    /// holds it, and any other for the time retained after it was last
    /// sent.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a secret's value is not UTF-8, and what the clock
    /// throws.
    #[php(sensitive(text))]
    pub fn sent(&self, text: &SecretText) -> PhpResult<()> {
        let mut secrets = Vec::new();
        let pieces: Vec<Value> = text
            .0
            .segments()
            .iter()
            .map(|segment| match segment {
                Segment::Plain(plain) => json!({ "plain": plain }),
                Segment::Secret(secret) => {
                    let place = secrets.len();
                    secrets.push(lent(
                        secret.expose().as_bytes(),
                        secret.name(),
                        secret.expires(),
                    ));
                    json!({ "secret": place })
                }
            })
            .collect();
        self.tell()?;
        let secrets: Vec<&Lent> = secrets.iter().collect();
        let pieces = Value::Array(pieces).to_string();
        self.engine.sent(&pieces, &secrets).map_err(unread)
    }

    /// How many values are many: `MANY_VALUES`, or what `crowdedPast()`
    /// set, for a caller to warn as it nears it.
    pub fn many(&self) -> i64 {
        i64::try_from(self.engine.many()).unwrap_or(i64::MAX)
    }

    /// How many values are held, where more are held than are many, told
    /// once each time it becomes so.
    ///
    /// # Errors
    ///
    /// What the clock throws.
    pub fn crowded(&self) -> PhpResult<Option<i64>> {
        self.tell()?;
        Ok(self
            .engine
            .crowded()
            .map(|held| i64::try_from(held).unwrap_or(i64::MAX)))
    }

    /// A redactor of the rules and every value held now.
    ///
    /// # Errors
    ///
    /// An `InvalidRule` where the rules are none a redactor can be made of,
    /// or the values are too many to be looked for at once: write nothing
    /// then. And what the clock throws.
    pub fn redactor(&self) -> PhpResult<Redactor> {
        self.tell()?;
        let engine = self.engine.redactor().map_err(invalid)?;
        Ok(Redactor::of(engine, self.marker.clone()))
    }

    /// A gate for every value held now of at least the shortest length.
    ///
    /// # Errors
    ///
    /// An `InvalidRule` of kind `known` where they are too many to be
    /// looked for at once, and what the clock throws.
    pub fn gate(&self) -> PhpResult<Gate> {
        self.tell()?;
        self.engine.gate().map(Gate::learned).map_err(invalid)
    }
}

impl Learned {
    /// Tells the engine the moment its clock tells, where it has one.
    ///
    /// # Errors
    ///
    /// What the clock throws, and a `TypeError` for what it answers that is
    /// no date.
    fn tell(&self) -> PhpResult<()> {
        if let Some(clock) = &self.clock {
            self.told.set(millis(time::told(Some(clock))?));
        }
        Ok(())
    }
}

/// `count` as the bridge counts, a number below 1 as 0, which it refuses.
fn count(count: i64) -> u32 {
    u32::try_from(count.max(0)).unwrap_or(u32::MAX)
}

/// `instant` in milliseconds since the Unix epoch, as the bridge reads one.
fn millis(instant: Timestamp) -> f64 {
    instant.as_duration().as_secs_f64() * 1000.0
}

/// A secret of `value`, with its `name` and when it `expires`, as the
/// bridge's secret, copied only into it.
fn lent(value: &[u8], name: Option<&str>, expires: Option<Timestamp>) -> Lent {
    Lent::new(value, name).with_expires_if(expires.map(millis))
}

/// `secret` as the bridge's secret.
fn handed(secret: &Secret) -> Lent {
    lent(secret.0.expose(), secret.0.name(), secret.0.expires())
}

/// That a secret's value is not UTF-8, which is all a value learned is: the
/// one refusal of the bridge's to a value handed.
fn unread(_: Failure) -> PhpException {
    not_text("a secret")
}
