//! What an application does once before it serves: run its migrations,
//! open its queues, and whatever else must have happened before the first
//! request is answered.

use std::error::Error;
use std::fmt;
use std::future::Future;

use lunarlight_port::Boxed;

use crate::wiring::Unwired;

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
    /// Its routes' handlers take what nothing gives them: a session where
    /// it admits none, say, or a parameter a route's template does not
    /// name. No step was run.
    Unwired {
        /// Each route and what it takes, in the order the routes were
        /// added.
        unwired: Vec<Unwired>,
    },
    /// It keeps work its host does not run: consumers of queues no message
    /// would be handed to, workflows, or scheduled jobs. No step was run.
    Unrun {
        /// What its host leaves undone, each in a word or two of the crate
        /// that added it, such as "the consumers of its queues".
        work: Vec<&'static str>,
    },
    /// Its contract describes routes a stranger is refused at before one is
    /// looked for, as [`App::admitting_first`](crate::App::admitting_first)
    /// has it, and does not name that refusal: a client would be answered
    /// what its document leaves out. No step was run.
    Unnamed {
        /// Each route, as `GET /notes/{id}`, in the order they were described.
        routes: Vec<String>,
    },
    /// It holds a connection open, a stream or a socket, and checks no
    /// `Origin` by [`App::listening`](crate::App::listening), nor says by
    /// [`App::any_origin`](crate::App::any_origin) that a page of any site may
    /// open one: a browser opens a socket to any site a page asks it to, with
    /// that site's cookies. No step was run.
    Unlistened {
        /// Each route, as `GET /feed`, or the connection its host holds, in
        /// the order they were added.
        routes: Vec<String>,
    },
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
            Self::Unwired { .. } => "unwired",
            Self::Unrun { .. } => "unrun",
            Self::Unnamed { .. } => "unnamed",
            Self::Unlistened { .. } => "unlistened",
            Self::Failed { .. } => "failed",
        }
    }

    /// The name of the step that failed, where one did.
    #[must_use]
    pub fn step(&self) -> Option<&str> {
        match self {
            Self::Failed { step, .. } => Some(step),
            Self::Unwired { .. }
            | Self::Unrun { .. }
            | Self::Unnamed { .. }
            | Self::Unlistened { .. } => None,
        }
    }
}

/// The step's name, and never its fault: its fault's own words may quote whatever it
/// connects to, a database's address and its password among them, and are
/// read through [`Error::source`] by a caller that chooses to.
impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unwired { unwired } => {
                let each: Vec<String> = unwired.iter().map(ToString::to_string).collect();
                write!(
                    f,
                    "the application lacks what its routes take: {}",
                    each.join("; ")
                )
            }
            Self::Unrun { work } => write!(
                f,
                "the application keeps what its host does not run: {}",
                work.join(", ")
            ),
            Self::Unnamed { routes } => write!(
                f,
                "the application's contract does not name the refusal of whom it admits first: {}",
                routes.join(", ")
            ),
            Self::Unlistened { routes } => write!(
                f,
                "the application holds connections a page of any site may open, and checks no origin: {}",
                routes.join(", ")
            ),
            Self::Failed { step, .. } => write!(f, "the start step `{step}` failed"),
        }
    }
}

/// Its kind and its sentence, and not a step's fault, as its `Display`.
impl fmt::Debug for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StartError")
            .field("kind", &self.kind())
            .field("said", &format_args!("{self}"))
            .finish_non_exhaustive()
    }
}

impl Error for StartError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unwired { .. }
            | Self::Unrun { .. }
            | Self::Unnamed { .. }
            | Self::Unlistened { .. } => None,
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
    use crate::wiring::Need;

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
        assert_eq!(failed.step(), Some("b"));
        assert_eq!(failed.to_string(), "the start step `b` failed");
        let source = failed.source().unwrap();
        assert_eq!(source.to_string(), "postgres://admin:hunter2@db");
        assert!(source.downcast_ref::<Refused>().is_some());
        let shown = format!("{failed:?}");
        assert_eq!(
            shown,
            r#"StartError { kind: "failed", said: the start step `b` failed, .. }"#
        );
        assert!(!shown.contains("hunter2"));
    }

    #[test]
    fn an_application_not_wired_names_each_route_and_what_it_takes() {
        let takes = |route| Unwired::of(route, None, vec![Need::parameter("id")]);
        let unwired: Vec<Unwired> = takes("GET /a").chain(takes("the fallback")).collect();
        let refused = StartError::Unwired { unwired };
        assert_eq!(refused.kind(), "unwired");
        assert_eq!(refused.step(), None);
        assert!(refused.source().is_none());
        assert_eq!(
            refused.to_string(),
            "the application lacks what its routes take: \
             GET /a takes the path's `id`, which its template does not name; \
             the fallback takes the path's `id`, which its template does not name"
        );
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
