//! `Lunarlight\Redact\Learned`: values learned while the process runs, and
//! removed from then on, over the crate's `Learned`.
//!
//! A redactor does not change, and a secret often becomes known only after
//! it was built: a token minted at run time, a secret read when it is first
//! needed. A `Learned` holds them as they come and hands out a redactor of
//! its rules and every value it holds, and a gate for them.
//!
//! It is told the time by PHP's clock, or the clock it was given, the
//! extension's own or PSR-20's, which an object of PHP's is and the engine
//! cannot call: the clock is asked before each call that may let a value go,
//! and the clock the engine reads, `Told`, tells it that moment. Held for
//! good, it is told the first instant there is, at which nothing is let go.
//!
//! How the values are held is set before the first is learned, as in every
//! language: a setting after that would say nothing of those held already.

use std::cell::OnceCell;
use std::num::NonZeroUsize;
use std::time::Duration;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendHashTable, Zval};
use jiff::Timestamp;
use lunarlight_redact::LearnedBuilder;

use super::given::not_text;
use super::{Gate, Redactor, Rules, invalid};
use crate::failure;
use crate::number::{self, held};
use crate::secret::{Secret, SecretText};
use crate::time::{self, Told};

/// Why rules that hand a value are refused where no redactor is made of
/// them alone.
const HANDS: &str =
    "values handed are a redactor's alone: hand them to the redactor that shows them";

/// Why a setting is refused once a value is learned: what is held was held
/// as the settings before it said.
const SETTLED: &str = "how the values are held is set before the first is learned";

/// Every value learned while the process runs. A dump shows the fewest
/// characters it removes a value of, how many values are many and whether
/// it is told the time, and none of the values.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Learned")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Learned {
    /// How the values are held, which its settings change until there is one.
    builder: LearnedBuilder,
    /// The values, from the first thing it is told or asked on.
    engine: OnceCell<lunarlight_redact::Learned>,
    /// What the redactors it hands out write in place of what they remove.
    marker: String,
    /// The fewest characters of a value it removes, as it was given.
    shortest: i64,
    /// The clock it is told the time by, where it was given one, and PHP's
    /// where it was not.
    clock: Option<Zval>,
    /// Whether it is held for good, told no time by any clock.
    for_good: bool,
    /// The moment its clock told last, which the engine reads.
    told: Told,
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

    /// Values learned for a redactor of `rules`, or of everything that
    /// ships where they are left out, as a `Redactor` is made of them, none
    /// of them yet, each left alone where it is shorter than `shortest`
    /// characters: a short value stands for every place its characters
    /// are. It lets go of a value by PHP's clock once it can no longer be
    /// valid, as in every language, unless it is given another clock, or
    /// none by `forGood()`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `shortest` is below 1, where `rules` hand a
    /// value, which is a redactor's alone, or where the key markers are
    /// drawn with is too short. A shape is checked when it is made, so no
    /// other rule is refused here; a marker no redactor can have is refused
    /// when a redactor is asked for, as the engine refuses it.
    pub fn __construct(shortest: i64, rules: Option<&Rules>) -> Result<Self, PhpException> {
        let least = counted(held(shortest), "the shortest value")?;
        Rules::given(rules, |rules| {
            if rules.hands() {
                return Err(failure::value_error(HANDS));
            }
            let builder = rules
                .builder()
                .map_err(|refusal| failure::value_error(refusal.to_string()))?;
            let told = Told::default();
            Ok(Self {
                builder: lunarlight_redact::Learned::builder(builder, least).timed(told.clone()),
                engine: OnceCell::new(),
                marker: rules.marker().to_owned(),
                shortest,
                clock: None,
                for_good: false,
                told,
            })
        })
    }

    /// What a dump shows of it, and none of the values it holds.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("shortest", self.shortest)?;
        shown.insert("many", self.many())?;
        shown.insert("timed", !self.for_good)?;
        Ok(shown)
    }

    /// It, letting go of a value by `clock`, a `Lunarlight\Clock\Clock` or
    /// a PSR-20 `ClockInterface`, once it can no longer be valid: `MARGIN`
    /// after its expiry where it has one, and `RETAINED` after it was last
    /// sent where it was only sent.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `clock` is neither, a `ValueError` once a value is
    /// learned, and what its `now()` throws.
    pub fn timed<'a>(
        self_: &'a ZendClassObject<Learned>,
        clock: &Zval,
    ) -> Result<&'a ZendClassObject<Learned>, PhpException> {
        // A clock that is none is refused when it is handed over, not at
        // the first value it would let go.
        time::told(Some(clock))?;
        let mut learned = self_.try_borrow_mut()?;
        learned.open()?;
        learned.clock = Some(clock.shallow_clone());
        learned.for_good = false;
        Ok(self_)
    }

    /// It, without a clock, so no value is let go, whenever it expires.
    ///
    /// # Errors
    ///
    /// A `ValueError` once a value is learned.
    pub fn for_good(
        self_: &ZendClassObject<Learned>,
    ) -> Result<&ZendClassObject<Learned>, PhpException> {
        let mut learned = self_.try_borrow_mut()?;
        learned.open()?;
        learned.clock = None;
        learned.for_good = true;
        Ok(self_)
    }

    /// It, holding a value `seconds` past its expiry.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `seconds` is no length of time, one below none
    /// among them, and once a value is learned.
    pub fn margin(
        self_: &ZendClassObject<Learned>,
        seconds: f64,
    ) -> Result<&ZendClassObject<Learned>, PhpException> {
        let mut learned = self_.try_borrow_mut()?;
        learned.builder = learned.open()?.margin(duration(seconds)?);
        Ok(self_)
    }

    /// It, holding a value that was only sent for `seconds` after it was
    /// last sent.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `seconds` is no length of time, one below none
    /// among them, and once a value is learned.
    pub fn retained(
        self_: &ZendClassObject<Learned>,
        seconds: f64,
    ) -> Result<&ZendClassObject<Learned>, PhpException> {
        let mut learned = self_.try_borrow_mut()?;
        learned.builder = learned.open()?.retained(duration(seconds)?);
        Ok(self_)
    }

    /// It, taking `many` values for many.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `many` is below 1, and once a value is learned.
    pub fn crowded_past(
        self_: &ZendClassObject<Learned>,
        many: i64,
    ) -> Result<&ZendClassObject<Learned>, PhpException> {
        let mut learned = self_.try_borrow_mut()?;
        let many = counted(held(many), "how many are many")?;
        learned.builder = learned.open()?.crowded_past(many);
        Ok(self_)
    }

    /// It, removing each value in every `Spelling` as well as as it is.
    ///
    /// # Errors
    ///
    /// A `ValueError` once a value is learned.
    pub fn spelled(
        self_: &ZendClassObject<Learned>,
    ) -> Result<&ZendClassObject<Learned>, PhpException> {
        let mut learned = self_.try_borrow_mut()?;
        learned.builder = learned.open()?.spelled();
        Ok(self_)
    }

    /// `secret` held for as long as the process runs, and each line of a
    /// value that spans lines on its own as well. A secret that carries when
    /// it expires is held as `keepUntil()` holds it.
    ///
    /// Every line of at least the shortest length is held, whatever it
    /// reads as, so a whole document kept as a secret makes each of its
    /// lines a known value, the lines that are no secret among them.
    ///
    /// # Errors
    ///
    /// A `TypeError` where its value is not UTF-8, and what the clock
    /// throws.
    #[php(sensitive(secret))]
    pub fn keep(&self, secret: &Secret) -> Result<(), PhpException> {
        self.tell()?;
        self.held().keep(&handed(secret)?);
        Ok(())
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
    pub fn keep_until(&self, secret: &Secret, expires: &Zval) -> Result<(), PhpException> {
        let expires = time::given(expires)?;
        self.tell()?;
        self.held().keep_until(&handed(secret)?, expires);
        Ok(())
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
    pub fn sent(&self, text: &SecretText) -> Result<(), PhpException> {
        self.tell()?;
        self.held().sent(&text.0);
        Ok(())
    }

    /// How many values are many: `MANY_VALUES`, or what `crowdedPast()`
    /// set, for a caller to warn as it nears it.
    pub fn many(&self) -> i64 {
        number::whole(self.builder.many().get())
    }

    /// How many values are held, where more are held than are many, told
    /// once each time it becomes so.
    ///
    /// # Errors
    ///
    /// What the clock throws.
    pub fn crowded(&self) -> Result<Option<i64>, PhpException> {
        self.tell()?;
        Ok(self.held().crowded().map(number::whole))
    }

    /// A redactor of the rules and every value held now.
    ///
    /// # Errors
    ///
    /// An `InvalidRule` where the rules are none a redactor can be made of,
    /// or the values are too many to be looked for at once: write nothing
    /// then. And what the clock throws.
    pub fn redactor(&self) -> Result<Redactor, PhpException> {
        self.tell()?;
        let engine = self.held().redactor().map_err(invalid)?;
        Ok(Redactor::of(engine, self.marker.clone()))
    }

    /// A gate for every value held now of at least the shortest length.
    ///
    /// # Errors
    ///
    /// An `InvalidRule` of kind `known` where they are too many to be
    /// looked for at once, and what the clock throws.
    pub fn gate(&self) -> Result<Gate, PhpException> {
        self.tell()?;
        self.held().gate().map(Gate::learned).map_err(invalid)
    }
}

impl Learned {
    /// How the values are held, to be set otherwise.
    ///
    /// # Errors
    ///
    /// A `ValueError` once it was told or asked of a value.
    fn open(&self) -> Result<LearnedBuilder, PhpException> {
        match self.engine.get() {
            Some(_) => Err(failure::value_error(SETTLED)),
            None => Ok(self.builder.clone()),
        }
    }

    /// The values, which its settings hold for from now on.
    fn held(&self) -> &lunarlight_redact::Learned {
        self.engine.get_or_init(|| self.builder.clone().build())
    }

    /// Tells the engine the moment its clock tells, PHP's where it was
    /// given none, and no moment where it is held for good.
    ///
    /// # Errors
    ///
    /// What the clock throws, and a `TypeError` for what it answers that is
    /// no date.
    fn tell(&self) -> Result<(), PhpException> {
        self.told.set(if self.for_good {
            Timestamp::MIN
        } else {
            time::told(self.clock.as_ref())?
        });
        Ok(())
    }
}

/// `secret` as the crate's secret of a text, with its name, its hosts and
/// its expiry.
///
/// # Errors
///
/// A `TypeError` where its value is not UTF-8, which is all a value learned
/// is.
fn handed(secret: &Secret) -> Result<lunarlight_secret::Secret<String>, PhpException> {
    secret.text().map_err(|_| not_text("a secret"))
}

/// `count` as a count above 0.
///
/// # Errors
///
/// A `ValueError` where it is 0, which says what `what` is.
fn counted(count: u32, what: &str) -> Result<NonZeroUsize, PhpException> {
    usize::try_from(count)
        .ok()
        .and_then(NonZeroUsize::new)
        .ok_or_else(|| failure::value_error(format!("{what} is 0")))
}

/// `seconds` as a duration, to the nanosecond.
///
/// # Errors
///
/// A `ValueError` where it is no number, is below none, or is longer than a
/// duration can be: a margin below none would let a value go before it
/// expires.
fn duration(seconds: f64) -> Result<Duration, PhpException> {
    Duration::try_from_secs_f64(seconds).map_err(|_| {
        failure::value_error(
            "the seconds are no duration: not a number, below none, or past what one holds",
        )
    })
}
