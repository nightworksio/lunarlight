//! How a check came out.

use std::fmt;

use serde::Serialize;

/// How a check came out, in the four words every renderer and every other
/// language's implementation spells the same way.
///
/// There are four and no more because a reader decides one of four things:
/// nothing to do, something worth doing, something that must be done, or
/// nothing is known. A doctor that also prints a remark for the record, with
/// nothing to repair, answers [`Ok`](Self::Ok) and says the remark in the
/// finding's `what`.
///
/// The variants are declared in the order a reader says them, which is not
/// the order of how bad they are, so this type has no `Ord`. What is worse
/// than what is [`worst`](Self::worst).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(description = "How a check came out."))]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// What was checked holds.
    Ok,
    /// It holds, at a cost or a risk worth knowing. Nothing is broken yet.
    Warn,
    /// It does not hold, and something will not work until it is repaired.
    Fail,
    /// It was not checked, so nothing is known either way.
    Skip,
}

impl Status {
    /// Every status, in the order a summary counts them.
    pub const ALL: [Self; 4] = [Self::Fail, Self::Warn, Self::Ok, Self::Skip];

    /// The status as the JSON report and the text renderer spell it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Fail => "fail",
            Self::Skip => "skip",
        }
    }

    /// The worse of two statuses, which is how a report's own status is
    /// made from its checks'.
    ///
    /// A failure outranks a warning, and a warning outranks a check that
    /// holds. A skipped check ranks below one that holds: it found nothing
    /// wrong, and it also found nothing, so any check that did answer
    /// speaks for the report before it does.
    #[must_use]
    pub const fn worst(self, other: Self) -> Self {
        if other.rank() > self.rank() {
            other
        } else {
            self
        }
    }

    /// How bad the status is, for [`worst`](Self::worst) alone.
    const fn rank(self) -> u8 {
        match self {
            Self::Skip => 0,
            Self::Ok => 1,
            Self::Warn => 2,
            Self::Fail => 3,
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_status_is_spelled_the_same_in_text_and_in_json() {
        let spelled: Vec<(String, String)> = Status::ALL
            .iter()
            .map(|status| (status.to_string(), serde_json::to_string(status).unwrap()))
            .collect();
        assert_eq!(
            spelled,
            [
                ("fail".to_owned(), "\"fail\"".to_owned()),
                ("warn".to_owned(), "\"warn\"".to_owned()),
                ("ok".to_owned(), "\"ok\"".to_owned()),
                ("skip".to_owned(), "\"skip\"".to_owned()),
            ]
        );
    }

    #[test]
    fn the_worse_of_two_statuses_is_the_same_whichever_is_asked() {
        use Status::{Fail, Ok, Skip, Warn};
        let ranked = [Skip, Ok, Warn, Fail];
        for (low, lower) in ranked.iter().enumerate() {
            for (high, higher) in ranked.iter().enumerate() {
                let expected = if high > low { higher } else { lower };
                assert_eq!(lower.worst(*higher), *expected, "{lower} and {higher}");
                assert_eq!(higher.worst(*lower), *expected, "{higher} and {lower}");
            }
        }
    }
}
