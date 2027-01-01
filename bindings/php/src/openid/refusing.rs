//! A refusal of a credential as PHP throws one, constructs one and asks one
//! of its cases what it says: `openid`'s of a token and `webhook`'s of a
//! delivery are each an exception of a `Reason`, what it is about and a
//! `Timing`, in the words of a refusal of its crate. What they do alike is
//! done here, over what each says of itself by [`Timed`], [`Reasoned`] and
//! [`Refusing`].

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::enum_::RegisteredEnum;
use ext_php_rs::flags::{DataType, MethodFlags};
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;
use lunarlight_said::Says;

use crate::cases;
use crate::thrown::{self, Made};

/// A `Timing`: which time of a credential is not accepted.
pub(crate) trait Timed: RegisteredEnum + RegisteredClass + Copy {
    /// What a refusal says of the time, in the engine's words.
    fn words(self) -> String;
}

/// A `Reason`: why a credential is refused.
pub(crate) trait Reasoned: RegisteredEnum + RegisteredClass + Copy {
    /// The times beside it.
    type Timing: Timed;
    /// The crate's refusal.
    type Engine: Says;

    /// The crate's refusal of this reason, about `what` and of the time
    /// `timing`.
    fn engine(self, what: &str, timing: Option<Self::Timing>) -> Self::Engine;
}

/// A `Refused`: the exception a refusal is thrown as.
pub(crate) trait Refusing: RegisteredClass {
    /// Its reasons.
    type Reason: Reasoned;

    /// The fields of one of `reason`, about `what` and of the time `timing`,
    /// which is `refusal`.
    fn holding(
        reason: Self::Reason,
        what: Option<String>,
        timing: Option<TimingOf<Self>>,
        refusal: EngineOf<Self>,
    ) -> Self;
}

/// The times of the refusal `R`.
pub(crate) type TimingOf<R> = <<R as Refusing>::Reason as Reasoned>::Timing;

/// The crate's refusal the refusal `R` holds.
pub(crate) type EngineOf<R> = <<R as Refusing>::Reason as Reasoned>::Engine;

/// The refusal of `reason`, about `what` and of the time `timing`, in the
/// words of `refusal`, the crate's, with `previous` before it.
pub(crate) fn made<R: Refusing>(
    reason: R::Reason,
    what: Option<String>,
    timing: Option<TimingOf<R>>,
    refusal: EngineOf<R>,
    previous: Option<Zval>,
) -> Made<R> {
    let message = refusal.to_string();
    let said = refusal.said().into_owned();
    Made {
        said: Some(said),
        previous,
        ..Made::new(R::holding(reason, what, timing, refusal), message)
    }
}

/// The same with nothing before it, to be thrown.
pub(crate) fn thrown<R: Refusing>(
    reason: R::Reason,
    what: Option<String>,
    timing: Option<TimingOf<R>>,
    refusal: EngineOf<R>,
) -> PhpException {
    made::<R>(reason, what, timing, refusal, None).thrown()
}

/// Adds the constructor of `R` to its class, and `said()`.
pub(crate) fn constructor<R: Refusing>(class: ClassBuilder) -> ClassBuilder {
    let [reason, what, timing, previous] = parameters::<R>();
    thrown::saying(
        class.method(
            FunctionBuilder::new("__construct", construct::<R>)
                .arg(reason)
                .not_required()
                .arg(what)
                .arg(timing)
                .arg(previous),
            MethodFlags::Public,
        ),
    )
}

/// The parameters of the constructor of `R`.
fn parameters<R: Refusing>() -> [Arg<'static>; 4] {
    [
        Arg::new("reason", DataType::object(R::Reason::CLASS_NAME)),
        Arg::new("what", DataType::String)
            .allow_null()
            .default("null"),
        timing::<TimingOf<R>>(),
        Arg::new("previous", DataType::object("Throwable"))
            .allow_null()
            .default("null")
            .sensitive(),
    ]
}

/// The parameter `timing`, a case of `T` or `null`, which it is where it is
/// left out.
fn timing<T: Timed>() -> Arg<'static> {
    Arg::new("timing", DataType::object(T::CLASS_NAME))
        .allow_null()
        .default("null")
}

/// `new Refused(Reason $reason, ?string $what = null, ?Timing $timing =
/// null, ?Throwable $previous = null)`, which says what the engine says of
/// the reason.
extern "C" fn construct<R: Refusing>(call: &mut ExecuteData, _: &mut Zval) {
    crate::fault::caught(|| {
        let [mut reason, mut what, mut timing, mut previous] = parameters::<R>();
        if call
            .parser()
            .arg(&mut reason)
            .not_required()
            .arg(&mut what)
            .arg(&mut timing)
            .arg(&mut previous)
            .parse()
            .is_err()
        {
            return;
        }
        let made = (|| {
            let reason = cases::given::<R::Reason>(&mut reason, "reason")?;
            let what = cases::maybe::<String>(&mut what, "what")?;
            let timing = cases::maybe::<TimingOf<R>>(&mut timing, "timing")?;
            let previous = match previous.zval() {
                Some(given) if !given.is_null() => Some(thrown::throwable(given, "previous")?),
                _ => None,
            };
            let refusal = reason.engine(what.as_deref().unwrap_or_default(), timing);
            Ok(made::<R>(reason, what, timing, refusal, previous))
        })();
        thrown::construct(call, made);
    });
}

/// Registers the cases of `R` and of its times with their methods,
/// `Timing::says()` and `Reason::message()`.
///
/// # Errors
///
/// Where PHP refuses one, which it does only for a name in use.
pub(crate) fn register<R: Reasoned>() -> ext_php_rs::error::Result<()> {
    let says = FunctionBuilder::new("says", says::<R::Timing>);
    let message = FunctionBuilder::new("message", message::<R>)
        .arg(Arg::new("what", DataType::String))
        .not_required()
        .arg(timing::<R::Timing>());
    cases::register::<R::Timing>(vec![says.returns(DataType::String, false, false)])
        .and_then(|()| cases::register::<R>(vec![message.returns(DataType::String, false, false)]))
}

/// `Timing::says()`: what a refusal says of the time, in the engine's
/// words.
extern "C" fn says<T: Timed>(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        cases::answer(answered, cases::this::<T>(call).map(T::words));
    });
}

/// `Reason::message()`: what a refusal of the reason says, about `what`
/// and of the time `timing`, in the engine's words.
extern "C" fn message<R: Reasoned>(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let mut what = Arg::new("what", DataType::String);
        let mut timing = timing::<R::Timing>();
        if call
            .parser()
            .arg(&mut what)
            .not_required()
            .arg(&mut timing)
            .parse()
            .is_err()
        {
            return;
        }
        let given = cases::given::<String>(&mut what, "what")
            .and_then(|what| Ok((what, cases::maybe::<R::Timing>(&mut timing, "timing")?)));
        let said = given.and_then(|(what, timing)| {
            let reason = cases::this::<R>(call)?;
            Ok(reason.engine(&what, timing).to_string())
        });
        cases::answer(answered, said);
    });
}
