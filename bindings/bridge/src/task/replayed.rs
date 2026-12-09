//! An operation whose port is not awaited and that has nothing to undo:
//! it runs from the start each step with every answer given so far, and
//! asks the first question it has none for.

use std::collections::BTreeMap;

use super::{Answer, Machine, Ran, Step, step};

/// Every answer given so far, by the question it answers.
pub(crate) type Answers = BTreeMap<String, Answer>;

/// An operation that is run again with every answer given so far.
struct Replayed<F> {
    run: F,
    answers: Answers,
    asked: Option<String>,
}

impl<T, F: FnMut(&Answers) -> Ran<T> + Send> Machine<T> for Replayed<F> {
    fn go(&mut self, answer: Option<Answer>) -> Ran<T> {
        if let (Some(question), Some(answer)) = (self.asked.take(), answer) {
            self.answers.insert(question, answer);
        }
        let ran = (self.run)(&self.answers);
        if let Ran::Asks(question) = &ran {
            self.asked = Some(question.clone());
        }
        ran
    }
}

/// The first step of `run`, which is given every answer so far and asks
/// the first question it has none for.
pub(crate) fn replayed<T>(run: impl FnMut(&Answers) -> Ran<T> + Send + 'static) -> Step<T> {
    step(
        Box::new(Replayed {
            run,
            answers: Answers::new(),
            asked: None,
        }),
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Failure;
    use crate::testing::{asked, done};

    /// An operation that adds the numbers two questions are answered with,
    /// and counts how often it ran.
    fn adding() -> Step<(i64, u32)> {
        let mut runs = 0_u32;
        replayed(move |answers: &Answers| {
            runs = runs.saturating_add(1);
            let mut sum = 0_i64;
            for call in ["first", "second"] {
                let question = format!("{call}?");
                match answers.get(&question) {
                    Some(Answer::Ok(number)) => {
                        sum = sum.saturating_add(number.as_i64().unwrap_or_default());
                    }
                    Some(Answer::Error(_)) => {
                        return Ran::Done(Err(Failure::new("refused", "the port failed")));
                    }
                    None => return Ran::Asks(question),
                }
            }
            Ran::Done(Ok((sum, runs)))
        })
    }

    #[test]
    fn a_replayed_operation_is_run_again_with_every_answer_so_far() {
        let task = asked(adding());
        assert_eq!(task.question(), "first?");
        let task = asked(task.answer(r#"{ "ok": 2 }"#));
        assert_eq!(task.question(), "second?");
        assert_eq!(done(task.answer(r#"{ "ok": 3 }"#)), Ok((5, 3)));
        // A refusal of the second question is given with the first answer.
        let task = asked(asked(adding()).answer(r#"{ "ok": 2 }"#));
        let refused = done(task.answer(r#"{ "error": "unreachable" }"#)).unwrap_err();
        assert_eq!(refused.message, "the port failed");
    }

    #[test]
    fn a_refusal_is_answered_with_its_kind() {
        let asking = || {
            replayed(|answers: &Answers| match answers.get("q") {
                Some(Answer::Error(kind)) => Ran::Done(Err(Failure::new("refused", kind))),
                Some(Answer::Ok(_)) => Ran::Done(Ok(())),
                None => Ran::Asks("q".to_owned()),
            })
        };
        let failure = done(asked(asking()).answer(r#"{ "error": "bad_operand" }"#)).unwrap_err();
        assert_eq!(failure.message, "bad_operand");
        assert_eq!(done(asked(asking()).answer(r#"{ "ok": null }"#)), Ok(()));
    }
}
