//! What a host of `wasi:http` alone runs of an application.

use lunarlight_moth::Runs;

/// What a host of `wasi:http` alone runs of an application beside its
/// requests: the work it does once it has answered. It reads a body and
/// sends an answer as the application asks for the one and writes the
/// other. It has no timer, no trigger and no queue, so an application with
/// a scheduled job, a queue's consumer or a workflow is not started.
pub(crate) fn runs() -> Runs {
    Runs::nothing().afterwards().streams()
}

#[cfg(test)]
mod tests {
    use lunarlight_moth::{After, App, Feature, Then, conformance};
    use lunarlight_port::Boxed;

    use super::*;

    /// Work an application does once it has answered, here none.
    struct Quiet;

    impl After for Quiet {
        fn after(&self, _: Then) -> Option<Boxed<'static, ()>> {
            None
        }
    }

    /// A part of an application whose work this host does not run.
    struct Kept;

    impl Feature for Kept {
        fn work(&self) -> Option<&'static str> {
            Some("the consumers of its queues")
        }
    }

    #[test]
    fn an_application_of_work_after_its_answers_and_of_streams_is_started() {
        // The routes that read a body and answer with one piece by piece.
        let app = conformance::streaming(App::new(()).after(Quiet)).unwrap();
        assert!(lunarlight_moth::run(app.start(runs())).unwrap().is_ok());
        assert!(Quiet.after(Then::Stops).is_none());
    }

    #[test]
    fn an_application_of_work_this_host_does_not_run_is_not_started() {
        let refused = lunarlight_moth::run(App::new(()).keep(Kept).start(runs()));
        let refused = refused.unwrap().err().unwrap();
        assert_eq!(refused.kind(), "unrun");
    }
}
