//! An operation whose engine awaits its port: it stands where the port's
//! call stands, and goes on from there with the host's answer.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use lunarlight_port::Boxed;

use super::{Answer, Machine, Ran, Step, step};
use crate::failure::Failure;

/// Where a port the engine awaits leaves its question, and finds the
/// host's answer.
#[derive(Default)]
pub(crate) struct Desk(Mutex<Held>);

/// What is on a desk.
#[derive(Default)]
struct Held {
    asked: Option<String>,
    answered: Option<Answer>,
    /// Why an answer could not be read as what its port answers.
    unreadable: Option<Failure>,
}

impl Desk {
    fn held(&self) -> MutexGuard<'_, Held> {
        // Nothing that holds the lock can panic, so a poisoned lock holds
        // what it held.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The host's answer to `question`, once it is given.
    pub(crate) fn ask(self: &Arc<Self>, question: String) -> Asking {
        Asking {
            desk: Arc::clone(self),
            question: Some(question),
        }
    }

    /// That the answer could not be read as what its port answers, which
    /// `expected` says: the operation fails as a request, whatever the
    /// engine makes of the port's failure.
    pub(crate) fn unreadable(&self, expected: &str) {
        let failure = Failure::new(
            Failure::REQUEST,
            format_args!("the answer cannot be read: {expected}"),
        );
        self.held().unreadable.get_or_insert(failure);
    }
}

/// A port's call, waiting for the host to answer it.
pub(crate) struct Asking {
    desk: Arc<Desk>,
    question: Option<String>,
}

impl Future for Asking {
    type Output = Answer;

    fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Answer> {
        let asking = self.get_mut();
        let mut held = asking.desk.held();
        if let Some(answer) = held.answered.take() {
            return Poll::Ready(answer);
        }
        if let Some(question) = asking.question.take() {
            held.asked = Some(question);
        }
        Poll::Pending
    }
}

/// An operation whose engine awaits a port that asks on `desk`.
struct Suspended<T> {
    running: Boxed<'static, Result<T, Failure>>,
    desk: Arc<Desk>,
}

impl<T> Machine<T> for Suspended<T> {
    fn go(&mut self, answer: Option<Answer>) -> Ran<T> {
        if let Some(answer) = answer {
            self.desk.held().answered = Some(answer);
        }
        let polled = self
            .running
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()));
        let mut held = self.desk.held();
        match polled {
            Poll::Ready(done) => Ran::Done(held.unreadable.take().map_or(done, Err)),
            Poll::Pending => held.asked.take().map_or_else(
                || {
                    Ran::Done(Err(Failure::new(
                        Failure::UNANSWERED,
                        "the engine waited for an answer the bridge never gives",
                    )))
                },
                Ran::Asks,
            ),
        }
    }
}

/// The first step of `running`, an engine's future whose ports ask on
/// `desk`.
pub(crate) fn suspended<T: 'static>(
    desk: Arc<Desk>,
    running: impl Future<Output = Result<T, Failure>> + Send + 'static,
) -> Step<T> {
    step(
        Box::new(Suspended {
            running: Box::pin(running),
            desk,
        }),
        None,
    )
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::testing::{asked, done};

    /// A port that asks for a number, and an engine that adds the two it
    /// is given.
    async fn added(desk: Arc<Desk>) -> Result<i64, Failure> {
        let mut sum = 0_i64;
        for call in ["first", "second"] {
            match desk
                .ask(json!({ "port": "numbers", "call": call }).to_string())
                .await
            {
                Answer::Ok(Value::Number(number)) => {
                    sum = sum.saturating_add(number.as_i64().unwrap_or_default());
                }
                Answer::Ok(_) => {
                    desk.unreadable("a number");
                    return Err(Failure::new("refused", "the port failed"));
                }
                Answer::Error(_) => return Err(Failure::new("refused", "the port failed")),
            }
        }
        Ok(sum)
    }

    fn adding() -> Step<i64> {
        let desk = Arc::new(Desk::default());
        suspended(Arc::clone(&desk), added(desk))
    }

    #[test]
    fn a_suspended_operation_asks_each_question_and_resumes_where_it_stood() {
        let task = asked(adding());
        assert_eq!(task.question(), r#"{"call":"first","port":"numbers"}"#);
        let task = asked(task.answer(r#"{ "ok": 2 }"#));
        assert_eq!(task.question(), r#"{"call":"second","port":"numbers"}"#);
        assert_eq!(done(task.answer(r#"{ "ok": 3 }"#)), Ok(5));
    }

    #[test]
    fn a_port_that_failed_is_the_engines_to_answer_and_its_words_are_not_kept() {
        let failure = done(asked(adding()).answer(r#"{ "error": "unreachable" }"#));
        assert_eq!(failure.unwrap_err().kind, "refused");
        let words = r#"{ "error": "at db.internal:5432" }"#;
        let refused = done(asked(adding()).answer(words)).unwrap_err();
        assert_eq!(refused.kind, "request");
        assert!(!refused.message.contains("db.internal"), "{refused}");
        let empty = done(asked(adding()).answer(r#"{ "error": "" }"#)).unwrap_err();
        assert_eq!(empty.kind, "request");
    }

    #[test]
    fn an_answer_of_another_shape_is_the_hosts_mistake() {
        let wrong = done(asked(adding()).answer(r#"{ "ok": "two" }"#)).unwrap_err();
        assert_eq!(
            (wrong.kind, wrong.message.as_str()),
            ("request", "the answer cannot be read: a number")
        );
        for unread in [r#"{ "maybe": 2 }"#, r#"{ "ok": 1, "error": "x" }"#, "2"] {
            let failure = done(asked(adding()).answer(unread)).unwrap_err();
            assert_eq!(failure.kind, "request", "{unread}");
        }
    }

    #[test]
    fn an_engine_that_waits_on_no_question_is_a_failure_of_its_own() {
        let step = suspended(
            Arc::new(Desk::default()),
            std::future::pending::<Result<(), Failure>>(),
        );
        assert_eq!(done(step).unwrap_err().kind, "unanswered");
        let at_once = suspended(Arc::new(Desk::default()), std::future::ready(Ok(1)));
        assert_eq!(done(at_once), Ok(1));
    }
}
