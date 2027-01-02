//! What two works that share the one alarm a Durable Object has come to.

use std::time::Duration;

use lunarlight_queue::WorkError;

/// What two works that were each done came to as one, and the failure it
/// leaves out, where both failed: the one done again the soonest is what the
/// platform or the host goes by, and a work that will never be done is
/// neither's wait.
pub(crate) fn joined(
    first: Result<(), WorkError>,
    second: Result<(), WorkError>,
) -> (Result<(), WorkError>, Option<WorkError>) {
    match (first, second) {
        (Ok(()), only) | (only, Ok(())) => (only, None),
        (Err(first), Err(second)) => {
            if wait(&second) < wait(&first) {
                (Err(second), Some(first))
            } else {
                (Err(first), Some(second))
            }
        }
    }
}

/// How long until the work that failed so is done again, as the two are
/// compared: the platform's own wait before any that is named.
fn wait(failure: &WorkError) -> Duration {
    if failure.passes() {
        failure.named().unwrap_or_default()
    } else {
        Duration::MAX
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_works_fail_as_the_one_done_again_the_soonest() {
        let again = || Err(WorkError::again("busy"));
        let after = |seconds| Err(WorkError::after("later", Duration::from_secs(seconds)));
        let never = || Err(WorkError::never("gone"));
        assert_eq!(joined(Ok(()), Ok(())), (Ok(()), None));
        for failed in [again(), after(9), never()] {
            assert_eq!(joined(failed.clone(), Ok(())), (failed.clone(), None));
            assert_eq!(joined(Ok(()), failed.clone()), (failed, None));
        }
        for (sooner, later) in [
            (again(), after(9)),
            (after(8), after(9)),
            (after(9), never()),
            (again(), never()),
        ] {
            let told = (sooner.clone(), later.clone().err());
            assert_eq!(joined(sooner.clone(), later.clone()), told);
            assert_eq!(joined(later, sooner), told);
        }
        // Of two alike the first is answered.
        let other = Err(WorkError::again("other"));
        assert_eq!(joined(again(), other.clone()), (again(), other.err()));
    }
}
