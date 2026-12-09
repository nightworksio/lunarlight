//! The functions for numbers.

use fixed_decimal::{
    Decimal, RoundingIncrement, SignDisplay, SignedRoundingMode, UnsignedRoundingMode,
};

use lunarlight_locale::Tag;

use crate::function::{Asked, Call, Resolved};
use crate::localize::{self, Grouping};
use crate::{Direction, FunctionErrorKind, Number, PluralRules, Value, locales};

/// How many digits after the decimal point are written when a message does not
/// say, as in ICU and in JavaScript.
const FRACTION: i16 = 3;

/// How many digits are written when a message asks for at least so many.
const SIGNIFICANT: i16 = 21;

/// The increments there are, each of which is 1, 2, 5 or 25 with zeros.
const INCREMENTS: [&str; 15] = [
    "1", "2", "5", "10", "20", "25", "50", "100", "200", "250", "500", "1000", "2000", "2500",
    "5000",
];

/// The options a number is given to another function with.
const KNOWN: [&str; 12] = [
    "maximumFractionDigits",
    "maximumSignificantDigits",
    "minimumFractionDigits",
    "minimumIntegerDigits",
    "minimumSignificantDigits",
    "roundingIncrement",
    "roundingMode",
    "roundingPriority",
    "select",
    "signDisplay",
    "trailingZeroDisplay",
    "useGrouping",
];

/// A number as it is when no function says how. Nothing is chosen by it.
pub(crate) fn plain(number: &Number, locale: &Tag) -> Resolved {
    let mut asked = Asked::default();
    let mut written = number.decimal().clone();
    asked.round(&mut written, "number");
    Resolved {
        direction: Some(direction(locale)),
        ..Resolved::new(number.clone().into(), asked.write(written, locale))
    }
}

/// Which way what is written for this locale is read.
pub(crate) fn direction(locale: &Tag) -> Direction {
    if locales::is_rtl(locale) {
        Direction::Rtl
    } else {
        Direction::Ltr
    }
}

/// `:number`, `:integer`, `:offset` and `:percent`
pub(crate) fn number(name: &str, call: &Call) -> Result<Resolved, FunctionErrorKind> {
    let operand = call.operand.ok_or(FunctionErrorKind::BadOperand)?;
    let number = match &operand.value {
        Value::Number(number) => number.clone(),
        Value::Text(text) => text.parse().map_err(|_| FunctionErrorKind::BadOperand)?,
        Value::List(_) => return Err(FunctionErrorKind::BadOperand),
    };
    let (mut asked, hidden) = Asked::of(name, operand, call);
    let number = match name {
        "offset" => offset(&number, call)?,
        "integer" => number.rounded(),
        _ => number,
    };
    let mut written = number.decimal().clone();
    if name == "percent" {
        written.multiply_pow10(2);
    }
    asked.round(&mut written, name);
    let chooses = asked.keys(&written, call.locale);
    let mut text = asked.write(written, call.locale);
    if name == "percent" {
        let pattern = locales::find("percent", call.locale).unwrap_or("0%");
        text = pattern.replace('0', &text);
    }
    Ok(Resolved {
        options: asked.options,
        chooses: (!hidden).then_some(chooses),
        direction: Some(direction(call.locale)),
        errors: asked.errors,
        ..Resolved::new(Value::Number(number), text)
    })
}

impl Asked {
    /// The options a number is asked for with, its own before those of the
    /// function before it. And whether nothing can be chosen by it.
    fn of(name: &str, operand: &Resolved, call: &Call) -> (Self, bool) {
        let unknown: &[&str] = match name {
            "integer" => &[
                "maximumFractionDigits",
                "minimumFractionDigits",
                "minimumSignificantDigits",
            ],
            "percent" => &["minimumIntegerDigits", "roundingIncrement", "select"],
            _ => &[],
        };
        let mut asked = Self::default();
        // An option no function has is left out, or a long row of declarations
        // would have ever more of them.
        for option in KNOWN.iter().filter(|option| !unknown.contains(option)) {
            let value = call.options.get(*option);
            if let Some(value) = value.or_else(|| operand.options.get(*option)) {
                asked.options.insert((*option).to_owned(), value.clone());
            }
        }
        // How to choose is written where the variants are, or a translator
        // could not know which keys there can be.
        let elsewhere = operand.options.contains_key("select") || call.variable.contains("select");
        let elsewhere = elsewhere && !unknown.contains(&"select");
        if elsewhere {
            asked.options.remove("select");
            asked.errors.push(FunctionErrorKind::BadOption);
        }
        (asked, elsewhere)
    }

    /// An option that is a small number of digits.
    fn digits(&mut self, name: &str) -> Option<i16> {
        self.take(name, digits)
    }

    /// Rounds a number to what is written of it, zeros included.
    fn round(&mut self, number: &mut Decimal, name: &str) {
        let fraction = match name {
            "integer" | "percent" => 0,
            _ => FRACTION,
        };
        let least = self.digits("minimumFractionDigits").unwrap_or(0);
        let most = self.digits("maximumFractionDigits");
        let most = most.unwrap_or(fraction).max(least);
        let by_fraction = (most.saturating_neg(), least.saturating_neg());
        let first = number.nonzero_magnitude_start().saturating_add(1);
        let least = self.digits("minimumSignificantDigits");
        let most = self.digits("maximumSignificantDigits");
        let by_significant = least.or(most).map(|_| {
            let least = least.unwrap_or(1);
            (
                first.saturating_sub(most.unwrap_or(SIGNIFICANT).max(least)),
                first.saturating_sub(least),
            )
        });
        let priority = self.take("roundingPriority", |value| match value {
            "auto" => Some(None),
            "morePrecision" => Some(Some(true)),
            "lessPrecision" => Some(Some(false)),
            _ => None,
        });
        let (end, zeros) = match (by_significant, priority.flatten()) {
            (None, _) => by_fraction,
            (Some(by_significant), None) => by_significant,
            (Some(by_significant), Some(true)) => by_significant.min(by_fraction),
            (Some(by_significant), Some(false)) => by_significant.max(by_fraction),
        };
        let (increment, power) = self
            .take("roundingIncrement", increment)
            .unwrap_or_default();
        let mode = self.take("roundingMode", mode);
        let mode = mode.unwrap_or(SignedRoundingMode::Unsigned(
            UnsignedRoundingMode::HalfExpand,
        ));
        number.round_with_mode_and_increment(end.saturating_add(power), mode, increment);
        number.trim_end();
        number.pad_end(zeros);
        let strip = self.take("trailingZeroDisplay", |value| match value {
            "auto" => Some(false),
            "stripIfInteger" => Some(true),
            _ => None,
        });
        if strip == Some(true) {
            number.trim_end_if_integer();
        }
    }

    /// The keys a number chooses: itself, then its plural category.
    fn keys(&mut self, number: &Decimal, locale: &Tag) -> Vec<String> {
        let rules = self.take("select", |value| match value {
            "plural" => Some(Some(PluralRules::cardinal(locale))),
            "ordinal" => Some(Some(PluralRules::ordinal(locale))),
            "exact" => Some(None),
            _ => None,
        });
        let rules = rules.unwrap_or_else(|| Some(PluralRules::cardinal(locale)));
        let number = Number::from(number.clone());
        let category = rules.map(|rules| rules.category(&number).name().to_owned());
        [number.shortest()].into_iter().chain(category).collect()
    }

    fn write(&mut self, mut number: Decimal, locale: &Tag) -> String {
        number.pad_start(self.digits("minimumIntegerDigits").unwrap_or(1));
        let sign = self.take("signDisplay", |value| match value {
            "auto" => Some(SignDisplay::Auto),
            "always" => Some(SignDisplay::Always),
            "exceptZero" => Some(SignDisplay::ExceptZero),
            "negative" => Some(SignDisplay::Negative),
            "never" => Some(SignDisplay::Never),
            _ => None,
        });
        number.apply_sign_display(sign.unwrap_or_default());
        let grouping = self.take("useGrouping", |value| match value {
            "auto" => Some(Grouping::Auto),
            "always" => Some(Grouping::Always),
            "never" => Some(Grouping::Never),
            "min2" => Some(Grouping::Min2),
            _ => None,
        });
        localize::number(locale, &number, grouping.unwrap_or_default())
    }
}

/// The number an `:offset` makes of `number`.
fn offset(number: &Number, call: &Call) -> Result<Number, FunctionErrorKind> {
    let (add, subtract) = (call.options.get("add"), call.options.get("subtract"));
    let offset = match (add, subtract) {
        (Some(add), None) => digits(add),
        (None, Some(subtract)) => digits(subtract).and_then(i16::checked_neg),
        _ => None,
    };
    let offset = offset.ok_or(FunctionErrorKind::BadOption)?;
    let sum = number.plus(offset.into());
    sum.ok_or(FunctionErrorKind::UnsupportedOperation)
}

fn digits(text: &str) -> Option<i16> {
    let digits = text
        .parse()
        .ok()
        .filter(|digits| (0..100).contains(digits))?;
    (text == i16::to_string(&digits)).then_some(digits)
}

/// An increment, and the zeros after it.
fn increment(text: &str) -> Option<(RoundingIncrement, i16)> {
    let power = INCREMENTS
        .contains(&text)
        .then(|| text.matches('0').count())?;
    let increment = match text.trim_end_matches('0') {
        "2" => RoundingIncrement::MultiplesOf2,
        "5" => RoundingIncrement::MultiplesOf5,
        "25" => RoundingIncrement::MultiplesOf25,
        _ => RoundingIncrement::MultiplesOf1,
    };
    Some((increment, i16::try_from(power).ok()?))
}

fn mode(text: &str) -> Option<SignedRoundingMode> {
    let unsigned = match text {
        "ceil" => return Some(SignedRoundingMode::Ceil),
        "floor" => return Some(SignedRoundingMode::Floor),
        "halfCeil" => return Some(SignedRoundingMode::HalfCeil),
        "halfFloor" => return Some(SignedRoundingMode::HalfFloor),
        "expand" => UnsignedRoundingMode::Expand,
        "trunc" => UnsignedRoundingMode::Trunc,
        "halfExpand" => UnsignedRoundingMode::HalfExpand,
        "halfTrunc" => UnsignedRoundingMode::HalfTrunc,
        "halfEven" => UnsignedRoundingMode::HalfEven,
        _ => return None,
    };
    Some(SignedRoundingMode::Unsigned(unsigned))
}
