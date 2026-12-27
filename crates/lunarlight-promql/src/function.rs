//! The functions of the language, each with what it takes and what it does.

/// What an expression answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Type {
    /// A number for each step.
    Scalar,
    /// A sample for each series and step.
    Vector,
    /// Every sample of a range for each series.
    Matrix,
    /// A text.
    Text,
}

impl Type {
    /// Prometheus' word for it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Scalar => "scalar",
            Self::Vector => "vector",
            Self::Matrix => "matrix",
            Self::Text => "string",
        }
    }
}

/// A function of the language.
#[derive(Debug)]
pub(crate) struct Function {
    /// Its name.
    pub(crate) name: &'static str,
    /// What it takes, in order.
    pub(crate) takes: &'static [Type],
    /// How many of them it has to be given.
    pub(crate) fewest: usize,
    /// Whether the last of them may be given again and again.
    pub(crate) more: bool,
    /// What it answers.
    pub(crate) gives: Type,
    /// What it does.
    pub(crate) does: Does,
}

/// What a function does.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Does {
    /// Works out a number from each value alone.
    Math(fn(f64) -> f64),
    /// Reads each value as seconds since 1970 and answers a part of the date.
    Date(DatePart),
    /// Works out a number from the samples of a range.
    Over(Over),
    /// 1 where a selector finds nothing.
    Absent,
    /// 1 where a range holds nothing.
    AbsentOverTime,
    /// Holds each value between two bounds.
    Clamp,
    /// Holds each value at most at a bound.
    ClampMax,
    /// Holds each value at least at a bound.
    ClampMin,
    /// Rounds each value to a multiple of a number.
    Round,
    /// The one value of a vector of one.
    Scalar,
    /// A vector of one number with no labels.
    Vector,
    /// Orders series by their values, the largest first where it is so.
    Sort(bool),
    /// The moment of each sample.
    Timestamp,
    /// The moment of the step.
    Time,
    /// The circle's constant.
    Pi,
    /// Sets a label from another by a regular expression.
    LabelReplace,
    /// Sets a label to several others joined.
    LabelJoin,
    /// The quantile of a histogram's buckets.
    HistogramQuantile,
    /// The part of a histogram's values between two bounds.
    HistogramFraction,
    /// A part of a native histogram, which no number has.
    OfNativeHistogram,
}

/// A part of a date, in UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DatePart {
    /// How many days its month has.
    DaysInMonth,
    /// The day of its month, from 1.
    DayOfMonth,
    /// The day of its week, Sunday being 0.
    DayOfWeek,
    /// The day of its year, from 1.
    DayOfYear,
    /// The hour of its day.
    Hour,
    /// The minute of its hour.
    Minute,
    /// The month of its year, from 1.
    Month,
    /// Its year.
    Year,
}

/// What is worked out from the samples of a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Over {
    /// How much a counter grew in a second.
    Rate,
    /// How much a counter grew.
    Increase,
    /// How much a gauge changed.
    Delta,
    /// How much a counter grew in a second between its last two samples.
    InstantRate,
    /// How much a gauge changed between its last two samples.
    InstantDelta,
    /// How often a counter started again.
    Resets,
    /// How often a value changed.
    Changes,
    /// The slope of a line through the samples.
    Slope,
    /// Where such a line will be.
    Predict,
    /// The mean.
    Average,
    /// The values added up.
    Sum,
    /// How many there are.
    Count,
    /// The smallest.
    Least,
    /// The largest.
    Most,
    /// The first.
    First,
    /// The last.
    Last,
    /// 1, whatever they are.
    Present,
    /// The standard deviation.
    Deviation,
    /// The variance.
    Variance,
    /// A quantile.
    Quantile,
}

use Type::{Matrix, Scalar, Text, Vector};

/// A function that takes every one of `takes`.
const fn exact(name: &'static str, takes: &'static [Type], does: Does) -> Function {
    Function {
        name,
        takes,
        fewest: takes.len(),
        more: false,
        gives: Vector,
        does,
    }
}

/// A function of one vector.
const fn math(name: &'static str, does: fn(f64) -> f64) -> Function {
    exact(name, &[Vector], Does::Math(does))
}

/// A function of one range.
const fn over(name: &'static str, does: Over) -> Function {
    exact(name, &[Matrix], Does::Over(does))
}

/// A part of the date of a vector, or of the step where it is given none.
const fn date(name: &'static str, part: DatePart) -> Function {
    Function {
        fewest: 0,
        ..exact(name, &[Vector], Does::Date(part))
    }
}

/// A function that answers a scalar.
const fn scalar(name: &'static str, takes: &'static [Type], does: Does) -> Function {
    Function {
        gives: Scalar,
        ..exact(name, takes, does)
    }
}

/// Every stable function of Prometheus 3.17, in the order of their names.
pub(crate) static FUNCTIONS: [Function; 73] = [
    math("abs", f64::abs),
    exact("absent", &[Vector], Does::Absent),
    exact("absent_over_time", &[Matrix], Does::AbsentOverTime),
    math("acos", f64::acos),
    math("acosh", f64::acosh),
    math("asin", f64::asin),
    math("asinh", f64::asinh),
    math("atan", f64::atan),
    math("atanh", f64::atanh),
    over("avg_over_time", Over::Average),
    math("ceil", f64::ceil),
    over("changes", Over::Changes),
    exact("clamp", &[Vector, Scalar, Scalar], Does::Clamp),
    exact("clamp_max", &[Vector, Scalar], Does::ClampMax),
    exact("clamp_min", &[Vector, Scalar], Does::ClampMin),
    math("cos", f64::cos),
    math("cosh", f64::cosh),
    over("count_over_time", Over::Count),
    date("day_of_month", DatePart::DayOfMonth),
    date("day_of_week", DatePart::DayOfWeek),
    date("day_of_year", DatePart::DayOfYear),
    date("days_in_month", DatePart::DaysInMonth),
    math("deg", degrees),
    over("delta", Over::Delta),
    over("deriv", Over::Slope),
    math("exp", f64::exp),
    over("first_over_time", Over::First),
    math("floor", f64::floor),
    exact("histogram_avg", &[Vector], Does::OfNativeHistogram),
    exact("histogram_count", &[Vector], Does::OfNativeHistogram),
    exact(
        "histogram_fraction",
        &[Scalar, Scalar, Vector],
        Does::HistogramFraction,
    ),
    exact(
        "histogram_quantile",
        &[Scalar, Vector],
        Does::HistogramQuantile,
    ),
    exact("histogram_stddev", &[Vector], Does::OfNativeHistogram),
    exact("histogram_stdvar", &[Vector], Does::OfNativeHistogram),
    exact("histogram_sum", &[Vector], Does::OfNativeHistogram),
    date("hour", DatePart::Hour),
    over("idelta", Over::InstantDelta),
    over("increase", Over::Increase),
    over("irate", Over::InstantRate),
    Function {
        fewest: 3,
        more: true,
        ..exact("label_join", &[Vector, Text, Text, Text], Does::LabelJoin)
    },
    exact(
        "label_replace",
        &[Vector, Text, Text, Text, Text],
        Does::LabelReplace,
    ),
    over("last_over_time", Over::Last),
    math("ln", f64::ln),
    math("log10", f64::log10),
    math("log2", f64::log2),
    over("max_over_time", Over::Most),
    over("min_over_time", Over::Least),
    date("minute", DatePart::Minute),
    date("month", DatePart::Month),
    scalar("pi", &[], Does::Pi),
    exact(
        "predict_linear",
        &[Matrix, Scalar],
        Does::Over(Over::Predict),
    ),
    over("present_over_time", Over::Present),
    exact(
        "quantile_over_time",
        &[Scalar, Matrix],
        Does::Over(Over::Quantile),
    ),
    math("rad", radians),
    over("rate", Over::Rate),
    over("resets", Over::Resets),
    Function {
        fewest: 1,
        ..exact("round", &[Vector, Scalar], Does::Round)
    },
    scalar("scalar", &[Vector], Does::Scalar),
    math("sgn", sign),
    math("sin", f64::sin),
    math("sinh", f64::sinh),
    exact("sort", &[Vector], Does::Sort(false)),
    exact("sort_desc", &[Vector], Does::Sort(true)),
    math("sqrt", f64::sqrt),
    over("stddev_over_time", Over::Deviation),
    over("stdvar_over_time", Over::Variance),
    over("sum_over_time", Over::Sum),
    math("tan", f64::tan),
    math("tanh", f64::tanh),
    scalar("time", &[], Does::Time),
    exact("timestamp", &[Vector], Does::Timestamp),
    exact("vector", &[Scalar], Does::Vector),
    date("year", DatePart::Year),
];

/// The functions Prometheus has behind its flag for experiments, each
/// refused by its name.
pub(crate) const EXPERIMENTAL: [&str; 18] = [
    "double_exponential_smoothing",
    "end",
    "histogram_quantiles",
    "info",
    "integral",
    "mad_over_time",
    "max_of",
    "min_of",
    "range",
    "sort_by_label",
    "sort_by_label_desc",
    "start",
    "start_timestamp",
    "step",
    "ts_of_first_over_time",
    "ts_of_last_over_time",
    "ts_of_max_over_time",
    "ts_of_min_over_time",
];

/// `value` radians in degrees.
fn degrees(value: f64) -> f64 {
    value * (180.0 / std::f64::consts::PI)
}

/// `value` degrees in radians.
fn radians(value: f64) -> f64 {
    value * (std::f64::consts::PI / 180.0)
}

/// 1 for what is more than none, -1 for what is less, and else `value`: a
/// zero with its sign, or no number.
fn sign(value: f64) -> f64 {
    if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_function_is_named_once_and_in_order() {
        let names: Vec<&str> = FUNCTIONS.iter().map(|function| function.name).collect();
        assert!(names.is_sorted_by(|one, other| one < other), "{names:?}");
        assert!(names.iter().all(|name| !EXPERIMENTAL.contains(name)));
    }

    #[test]
    fn a_function_takes_and_gives_what_its_kind_does() {
        for (made, takes, fewest, gives) in [
            (math("abs", f64::abs), [Vector].as_slice(), 1, Vector),
            (over("rate", Over::Rate), &[Matrix], 1, Vector),
            (date("hour", DatePart::Hour), &[Vector], 0, Vector),
            (scalar("pi", &[], Does::Pi), &[], 0, Scalar),
            (
                scalar("scalar", &[Vector], Does::Scalar),
                &[Vector],
                1,
                Scalar,
            ),
        ] {
            let row = FUNCTIONS.iter().find(|row| row.name == made.name).unwrap();
            for function in [&made, row] {
                assert_eq!(function.takes, takes, "{}", made.name);
                assert_eq!(function.fewest, fewest, "{}", made.name);
                assert_eq!(function.gives, gives, "{}", made.name);
                assert!(!function.more, "{}", made.name);
            }
        }
    }

    #[test]
    fn every_function_has_to_be_given_no_more_than_it_takes() {
        for function in &FUNCTIONS {
            assert!(function.fewest <= function.takes.len(), "{}", function.name);
        }
    }

    #[test]
    fn an_angle_is_turned_and_a_sign_told() {
        assert_eq!(degrees(std::f64::consts::PI).to_bits(), 180.0_f64.to_bits());
        assert_eq!(radians(180.0).to_bits(), std::f64::consts::PI.to_bits());
        assert_eq!(sign(3.0).to_bits(), 1.0_f64.to_bits());
        assert_eq!(sign(-3.0).to_bits(), (-1.0_f64).to_bits());
        assert_eq!(sign(-0.0).to_bits(), (-0.0_f64).to_bits());
        assert!(sign(f64::NAN).is_nan());
    }
}
