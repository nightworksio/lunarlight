//! The question loop's one task handle, whichever operation hands it over:
//! a task that is not there refused by each call of it, and nothing to
//! free.

use lunarlight_c::task::{lunarlight_task_answer, lunarlight_task_free, lunarlight_task_question};

use super::surface::{Out, called};
use super::{declined, said};

#[test]
fn a_task_that_is_not_there_is_refused_by_each_call_of_it() {
    let question = called(|out, failure| lunarlight_task_question(None, out, failure));
    assert_eq!(said(&declined(question)), ("request", "the task is null"));
    let mut next = Out::uninit();
    let answer = called(|out, failure| {
        // SAFETY: the answer is lent for the call.
        unsafe { lunarlight_task_answer(None, b"{}".as_ptr(), 2, out, Some(&mut next), failure) }
    });
    assert_eq!(said(&declined(answer)), ("request", "the task is null"));
    lunarlight_task_free(None);
}
