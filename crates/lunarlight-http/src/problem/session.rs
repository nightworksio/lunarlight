//! A session a service would not open, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::session::{SessionError, SessionKind};

/// A sign-in refused is the account's to mend, and a session never handed
/// is the service's: either way the request that waited for it was not
/// sent.
impl Explain for SessionError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            SessionKind::Refused => {
                "Check the account the client signs in with, and that it may sign in."
            }
            SessionKind::Unopened => {
                "Check how the service hands its session: in a cookie, or in which header."
            }
        };
        Problem::new(
            code,
            "The service opened no session for the client.",
            "The request that needed one was not sent.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::SecretText;
    use lunarlight_testkit::StoppedClock;

    use super::*;
    use crate::flow::{Flow, Step};
    use crate::jar::Jar;
    use crate::session::Session;
    use crate::{Headers, Method, Request, Response};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        SIGNED_OUT = "ACME-6" { status: 502, title: "Signed out", docs: "See the detail." }
    }

    /// Asks for one page.
    struct One;

    impl Flow for One {
        type Output = ();
        type Error = SessionError;

        fn start(&mut self) -> Request {
            Request::new(Method::Get, SecretText::plain("https://api.example/a"))
        }

        fn answer(&mut self, _: Response) -> Result<Step<()>, SessionError> {
            Ok(Step::Done(()))
        }
    }

    #[test]
    fn a_session_not_opened_says_whose_it_is_to_mend() {
        let sign_in = Request::new(Method::Post, SecretText::plain("https://api.example/login"));
        let refusing = |status: u16| {
            let session = Session::signing_in(Jar::new(StoppedClock::default()), sign_in.clone());
            let mut flow = session.signed(One);
            flow.start();
            flow.answer(Response::new(status, Headers::default(), ""))
                .err()
                .unwrap()
        };
        for (error, todo) in [
            (refusing(401), "Check the account"),
            (refusing(200), "Check how the service hands"),
        ] {
            let explained = error.explain(SIGNED_OUT);
            assert_eq!(explained.code(), SIGNED_OUT);
            assert!(
                explained
                    .what()
                    .starts_with("The service opened no session")
            );
            assert!(explained.means().contains("not sent"));
            assert!(explained.todo().starts_with(todo), "{}", explained.todo());
            assert_eq!(explained.detail(), Some(error.to_string().as_str()));
        }
        // The flow asks for its page once the session is open.
        let answered = One.answer(Response::new(200, Headers::default(), ""));
        assert!(matches!(answered, Ok(Step::Done(()))));
    }
}
