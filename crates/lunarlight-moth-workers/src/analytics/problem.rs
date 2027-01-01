//! Why a metric, or a meter, is not written to Analytics Engine, explained.

use lunarlight_problem::{Code, Explain, Problem};

use super::{Cumulative, Unwritable};

/// The detail names the metric, and never an attribute's value.
impl Explain for Unwritable {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Cumulative { .. } => (
                "A metric counts cumulative points, which Analytics Engine would sum.",
                "Count delta points in the meter that is written to Analytics Engine.",
            ),
            Self::IndexTooLong { .. } => (
                "A metric's name is longer than an index of Analytics Engine.",
                "Give the metric a shorter name.",
            ),
            Self::TooManyBlobs { .. } => (
                "A point of a metric has more attributes than a data point holds.",
                "Measure with fewer attributes.",
            ),
            Self::BlobsTooLong { .. } => (
                "The attributes of a metric's point are longer than a data point holds.",
                "Measure with fewer or shorter attributes.",
            ),
            Self::TooManyDoubles { .. } => (
                "A point of a metric holds more numbers than a data point does.",
                "Give the histogram fewer bounds.",
            ),
            Self::Key { .. } => (
                "An attribute of a metric has a name that could not be read back.",
                "Name the attribute without a `=`.",
            ),
        };
        Problem::new(code, what, "None of the metric's points is written.", todo)
            .with_detail(&self.to_string())
    }
}

impl Explain for Cumulative {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The meter counts cumulative points, which Analytics Engine would sum.",
            "No metric of the meter is written.",
            "Make the meter with `Temporality::Delta`.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        HOST = "ACME-9" { status: 500, title: "Not measured", docs: "Change the metric." }
    }

    #[test]
    fn a_metric_that_is_not_written_says_what_to_change() {
        for (error, what, means, todo) in [
            (
                Unwritable::Cumulative {
                    metric: "visits".to_owned(),
                },
                "A metric counts cumulative points, which Analytics Engine would sum.",
                "None of the metric's points is written.",
                "Count delta points in the meter that is written to Analytics Engine.",
            ),
            (
                Unwritable::IndexTooLong {
                    metric: "visits".to_owned(),
                },
                "A metric's name is longer than an index of Analytics Engine.",
                "None of the metric's points is written.",
                "Give the metric a shorter name.",
            ),
            (
                Unwritable::TooManyBlobs {
                    metric: "visits".to_owned(),
                },
                "A point of a metric has more attributes than a data point holds.",
                "None of the metric's points is written.",
                "Measure with fewer attributes.",
            ),
            (
                Unwritable::BlobsTooLong {
                    metric: "visits".to_owned(),
                },
                "The attributes of a metric's point are longer than a data point holds.",
                "None of the metric's points is written.",
                "Measure with fewer or shorter attributes.",
            ),
            (
                Unwritable::TooManyDoubles {
                    metric: "visits".to_owned(),
                },
                "A point of a metric holds more numbers than a data point does.",
                "None of the metric's points is written.",
                "Give the histogram fewer bounds.",
            ),
            (
                Unwritable::Key {
                    metric: "visits".to_owned(),
                },
                "An attribute of a metric has a name that could not be read back.",
                "None of the metric's points is written.",
                "Name the attribute without a `=`.",
            ),
        ] {
            let problem = error.explain(HOST);
            assert_eq!(problem.code(), HOST);
            assert_eq!(
                (problem.what(), problem.means(), problem.todo()),
                (what, means, todo)
            );
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn a_meter_of_cumulative_points_says_how_to_make_one() {
        for (error, what, means, todo) in [(
            Cumulative,
            "The meter counts cumulative points, which Analytics Engine would sum.",
            "No metric of the meter is written.",
            "Make the meter with `Temporality::Delta`.",
        )] {
            let problem = error.explain(HOST);
            assert_eq!(problem.code(), HOST);
            assert_eq!(
                (problem.what(), problem.means(), problem.todo()),
                (what, means, todo)
            );
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
