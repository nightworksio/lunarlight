//! An operation whose engine awaits its port: it stands where the port's
//! call stands, and goes on from there with the host's answer.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};

use lunarlight_port::{Boxed, poll_once};
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{Answer, Machine, Ran, Step, step};
use crate::failure::{Failure, written};

/// Where a port the engine awaits leaves its question, and finds the
/// host's answer.
///
/// A desk holds one question at a time: the host is asked one question at
/// each step, and its answer is taken by the call that asked it. An engine
/// that awaited two calls of its ports at once would have one question put
/// over the other and the answer to one taken by the other, so a second
/// question put while one is outstanding ends the operation instead.
#[derive(Default)]
pub(crate) struct Desk(Mutex<Held>);

/// What is on a desk.
#[derive(Default)]
struct Held {
    asked: Option<String>,
    answered: Option<Answer>,
    /// Why the operation fails whatever its engine makes of it: an answer
    /// that could not be read as what its port answers, or a question put
    /// while another was outstanding.
    failed: Option<Failure>,
}

/// Why a port's call has no answer it can use.
pub(crate) enum Declined {
    /// The host answered, and its answer cannot be read as what the port
    /// answers: the operation fails as a request whatever comes of it.
    Unreadable,
    /// The host's port refused or failed, by this kind.
    Kind(String),
}

impl Declined {
    /// What a port's call comes to without an answer: what `unreadable`
    /// makes where the host's answer cannot be read, and what `failed`
    /// makes of the kind the host's port refused or failed by. Each port
    /// says what a kind means to it, and one whose engine has no word for
    /// it says nothing of it.
    pub(crate) fn either<E>(
        self,
        unreadable: impl FnOnce() -> E,
        failed: impl FnOnce(String) -> E,
    ) -> E {
        match self {
            Self::Unreadable => unreadable(),
            Self::Kind(kind) => failed(kind),
        }
    }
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

    /// What the host answers `question`, read as what its port answers,
    /// which `expected` says: the one way each port asks the host and
    /// reads its answer.
    ///
    /// The question is written before the call returns, so what it
    /// answers borrows neither the desk nor the question.
    pub(crate) fn call<T: DeserializeOwned + Send + 'static>(
        self: &Arc<Self>,
        question: &Value,
        expected: &'static str,
    ) -> impl Future<Output = Result<T, Declined>> + Send + use<T> {
        let asking = self.ask(written(question));
        let desk = Arc::clone(self);
        async move {
            match asking.await {
                Answer::Ok(given) => serde_json::from_value(given).map_err(|_| {
                    desk.unreadable(expected);
                    Declined::Unreadable
                }),
                Answer::Error(kind) => Err(Declined::Kind(kind)),
            }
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
        self.held().failed.get_or_insert(failure);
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
            if held.asked.is_some() {
                // A second question at once would be put over the first.
                held.failed.get_or_insert(Failure::new(
                    Failure::UNANSWERED,
                    "the engine asked a second question before the first was answered",
                ));
            } else {
                held.asked = Some(question);
            }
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
        let polled = poll_once(self.running.as_mut());
        let mut held = self.desk.held();
        match polled {
            Poll::Ready(done) => Ran::Done(held.failed.take().map_or(done, Err)),
            Poll::Pending => {
                if let Some(failed) = held.failed.take() {
                    return Ran::Done(Err(failed));
                }
                held.asked.take().map_or_else(
                    || {
                        Ran::Done(Err(Failure::new(
                            Failure::UNANSWERED,
                            "the engine waited for an answer the bridge never gives",
                        )))
                    },
                    Ran::Asks,
                )
            }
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
    fn a_step_turned_is_answered_as_it_was_and_done_with_its_answer_turned() {
        let task = asked(adding().map(|sum| sum.saturating_mul(10)));
        let task = asked(task.answer(r#"{ "ok": 2 }"#));
        assert_eq!(done(task.answer(r#"{ "ok": 3 }"#)), Ok(50));
        let failed = asked(adding().map(|sum| sum.to_string()));
        let failure = done(failed.answer(r#"{ "error": "down" }"#)).unwrap_err();
        assert_eq!(failure.kind, "refused");
        let at_once = suspended(Arc::new(Desk::default()), std::future::ready(Ok(4)));
        assert_eq!(done(at_once.map(|four: i32| four.saturating_add(1))), Ok(5));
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
    fn a_second_question_while_one_is_outstanding_ends_the_operation() {
        let desk = Arc::new(Desk::default());
        let both = {
            let desk = Arc::clone(&desk);
            async move {
                let first =
                    desk.call::<i64>(&json!({ "port": "numbers", "call": "first" }), "a number");
                let second =
                    desk.call::<i64>(&json!({ "port": "numbers", "call": "second" }), "a number");
                let mut first = Box::pin(first);
                let mut second = Box::pin(second);
                // Each is polled once, as a join of the two would poll them.
                let _ = poll_once(first.as_mut());
                let _ = poll_once(second.as_mut());
                Ok::<i64, Failure>(0)
            }
        };
        // The engine waits on for ever after the two: the second question
        // ends the operation, not the wait.
        let mut both = Box::pin(both);
        let waiting = std::future::poll_fn(move |context| {
            let _ = both.as_mut().poll(context);
            Poll::<Result<i64, Failure>>::Pending
        });
        let failure = done(suspended(desk, waiting)).unwrap_err();
        assert_eq!(
            (failure.kind, failure.message.as_str()),
            (
                "unanswered",
                "the engine asked a second question before the first was answered"
            )
        );
    }

    #[test]
    fn a_question_polled_again_before_its_answer_is_asked_once() {
        let desk = Arc::new(Desk::default());
        let asking = {
            let desk = Arc::clone(&desk);
            async move {
                let question = json!({ "port": "numbers", "call": "first" }).to_string();
                let mut asking = Box::pin(desk.ask(question));
                // A join polls each part again whenever another wakes it.
                let _ = poll_once(asking.as_mut());
                Ok::<bool, Failure>(matches!(asking.await, Answer::Ok(value) if value == 2))
            }
        };
        let task = asked(suspended(desk, asking));
        assert_eq!(task.question(), r#"{"call":"first","port":"numbers"}"#);
        assert_eq!(done(task.answer(r#"{ "ok": 2 }"#)), Ok(true));
    }

    #[test]
    fn a_call_reads_the_answer_as_its_port_answers_or_declines() {
        let asking = |desk: Arc<Desk>| async move {
            match desk
                .call::<i64>(&json!({ "port": "numbers", "call": "one" }), "a number")
                .await
            {
                Ok(number) => Ok(number),
                Err(Declined::Unreadable) => Err(Failure::new("refused", "unreadable")),
                Err(Declined::Kind(kind)) => Err(Failure::new("refused", kind)),
            }
        };
        let step = |desk: Arc<Desk>| suspended(Arc::clone(&desk), asking(desk));
        let task = asked(step(Arc::new(Desk::default())));
        assert_eq!(task.question(), r#"{"call":"one","port":"numbers"}"#);
        assert_eq!(done(task.answer(r#"{ "ok": 7 }"#)), Ok(7));
        let declined = asked(step(Arc::new(Desk::default())));
        let failure = done(declined.answer(r#"{ "error": "down" }"#)).unwrap_err();
        assert_eq!(
            (failure.kind, failure.message.as_str()),
            ("refused", "down")
        );
        let unread = asked(step(Arc::new(Desk::default())));
        let failure = done(unread.answer(r#"{ "ok": "seven" }"#)).unwrap_err();
        assert_eq!(
            (failure.kind, failure.message.as_str()),
            ("request", "the answer cannot be read: a number")
        );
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
