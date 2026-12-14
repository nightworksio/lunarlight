//! The bridge's `egress` module, through the C ABI.

use lunarlight_c::egress::{
    LunarlightEgress, LunarlightLookupTask, lunarlight_egress_dialing, lunarlight_egress_free,
    lunarlight_egress_new, lunarlight_egress_opening, lunarlight_lookup_task_answer,
    lunarlight_lookup_task_free, lunarlight_lookup_task_question,
};

use super::secret::{Secret, handles, lent};
use super::{Asking, Failure, Owned, Step, called, stepped, text};

/// A policy of where a connection may be made.
pub struct Egress(pub Owned<LunarlightEgress>);

/// What a dial or a handshake that passed answers, as JSON.
pub struct Lookup(pub String);

impl From<Lookup> for String {
    fn from(lookup: Lookup) -> Self {
        lookup.0
    }
}

impl Egress {
    pub fn new(policy: &str) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the policy is lent for the call.
            unsafe { lunarlight_egress_new(policy.as_ptr(), policy.len(), out, failure) }
        })
        .map(|made| Self(Owned::new(made, lunarlight_egress_free)))
    }

    pub fn dialing(&self, dial: &str) -> Step<Lookup> {
        stepped(
            |out, task, failure| {
                // SAFETY: the dial is lent for the call.
                unsafe {
                    lunarlight_egress_dialing(
                        self.0.lent(),
                        dial.as_ptr(),
                        dial.len(),
                        out,
                        task,
                        failure,
                    )
                }
            },
            |task, out, failure| lunarlight_lookup_task_question(task, out, failure),
            |answer| Lookup(text(answer)),
        )
    }

    pub fn opening(&self, handshake: &str, secrets: &[&Secret]) -> Step<Lookup> {
        let handles = handles(secrets);
        stepped(
            |out, task, failure| {
                // SAFETY: the handshake and the handles are lent for the
                // call.
                unsafe {
                    lunarlight_egress_opening(
                        self.0.lent(),
                        handshake.as_ptr(),
                        handshake.len(),
                        lent(&handles),
                        out,
                        task,
                        failure,
                    )
                }
            },
            |task, out, failure| lunarlight_lookup_task_question(task, out, failure),
            |answer| Lookup(text(answer)),
        )
    }
}

impl Asking for Lookup {
    type Handle = LunarlightLookupTask;

    fn answer(task: Box<LunarlightLookupTask>, answer: &str) -> Step<Self> {
        stepped(
            |out, next, failure| {
                // SAFETY: the answer is lent for the call, which takes the
                // task.
                unsafe {
                    lunarlight_lookup_task_answer(
                        Some(task),
                        answer.as_ptr(),
                        answer.len(),
                        out,
                        next,
                        failure,
                    )
                }
            },
            |task, out, failure| lunarlight_lookup_task_question(task, out, failure),
            |answer| Self(text(answer)),
        )
    }

    fn free(task: Box<LunarlightLookupTask>) {
        lunarlight_lookup_task_free(Some(task));
    }
}
