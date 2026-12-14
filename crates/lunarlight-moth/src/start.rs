//! What an application does once before it serves: run its migrations,
//! open its queues, and whatever else must have happened before the first
//! request is answered.

use std::error::Error;
use std::fmt;
use std::future::Future;

use lunarlight_port::Boxed;

/// A fault of a step, its type forgotten.
pub(crate) type Fault = Box<dyn Error + Send + Sync + 'static>;

/// A step an application runs as it starts, under its name.
pub(crate) struct Step {
    /// What the application calls it.
    pub(crate) name: String,
    /// The work, which has not begun.
    pub(crate) work: Boxed<'static, Result<(), Fault>>,
}

impl Step {
    /// The step `name` of `work`, whose answer is dropped where it
    /// succeeds and kept where it fails.
    pub(crate) fn new<T, E>(
        name: String,
        work: impl Future<Output = Result<T, E>> + Send + 'static,
    ) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        let work = async move {
            match work.await {
                Ok(_) => Ok(()),
                Err(fault) => Err(Box::new(fault) as Fault),
            }
        };
        Self {
            name,
            work: Box::pin(work),
        }
    }
}

/// Why an application did not start.
#[non_exhaustive]
pub enum StartError {
    /// A step failed, and those after it were not run. The step's own error
    /// is the source.
    Failed {
        /// What the application calls the step.
        step: String,
        /// The step's own error.
        fault: Fault,
    },
}

impl StartError {
    /// The error's kind, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Failed { .. } => "failed",
        }
    }

    /// The name of the step that failed.
    #[must_use]
    pub fn step(&self) -> &str {
        match self {
            Self::Failed { step, .. } => step,
        }
    }
}

/// The step's name alone: its fault's own words may quote whatever it
/// connects to, a database's address and its password among them, and are
/// read through [`Error::source`] by a caller that chooses to.
impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed { step, .. } => write!(f, "the start step `{step}` failed"),
        }
    }
}

/// Its kind and its step, and not its fault, as its `Display`.
impl fmt::Debug for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StartError")
            .field("kind", &self.kind())
            .field("step", &self.step())
            .finish_non_exhaustive()
    }
}

impl Error for StartError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Failed { fault, .. } => Some(&**fault),
        }
    }
}

/// Runs `steps` in the order they are given, and stops at the first that
/// fails.
pub(crate) async fn run(steps: Vec<Step>) -> Result<(), StartError> {
    for step in steps {
        if let Err(fault) = step.work.await {
            return Err(StartError::Failed {
                step: step.name,
                fault,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::task::Poll;

    use lunarlight_port::poll_once;

    use super::*;

    /// A step's error, which quotes what it connected to.
    #[derive(Debug)]
    struct Refused(&'static str);

    impl fmt::Display for Refused {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.0)
        }
    }

    impl Error for Refused {}

    /// A step `name` that writes its name into `ran`, and fails where
    /// `fails`.
    fn step(name: &'static str, ran: &Arc<Mutex<Vec<&'static str>>>, fails: bool) -> Step {
        let ran = Arc::clone(ran);
        Step::new(name.to_owned(), async move {
            ran.lock().unwrap().push(name);
            if fails {
                Err(Refused("postgres://admin:hunter2@db"))
            } else {
                Ok(name.len())
            }
        })
    }

    #[test]
    fn steps_run_in_their_order_until_one_fails() {
        let ran = Arc::new(Mutex::new(Vec::new()));
        let steps = vec![
            step("a", &ran, false),
            step("b", &ran, true),
            step("c", &ran, false),
        ];
        // The second step fails at once.
        let failed = lunarlight_testkit::answered(run(steps))
            .unwrap()
            .unwrap_err();
        assert_eq!(*ran.lock().unwrap(), ["a", "b"]);
        assert_eq!(failed.kind(), "failed");
        assert_eq!(failed.step(), "b");
        assert_eq!(failed.to_string(), "the start step `b` failed");
        let source = failed.source().unwrap();
        assert_eq!(source.to_string(), "postgres://admin:hunter2@db");
        assert!(source.downcast_ref::<Refused>().is_some());
        let shown = format!("{failed:?}");
        assert_eq!(shown, r#"StartError { kind: "failed", step: "b", .. }"#);
        assert!(!shown.contains("hunter2"));
    }

    #[test]
    fn no_step_or_steps_that_succeed_start_the_application() {
        let ran = Arc::new(Mutex::new(Vec::new()));
        assert!(matches!(poll_once(run(Vec::new())), Poll::Ready(Ok(()))));
        let steps = vec![step("a", &ran, false), step("b", &ran, false)];
        assert!(matches!(poll_once(run(steps)), Poll::Ready(Ok(()))));
        assert_eq!(*ran.lock().unwrap(), ["a", "b"]);
    }
}
