//! The bridge's `webhook` module, through the C ABI.

#[cfg(feature = "webhook-id-token")]
use lunarlight_c::webhook::id_token::{
    LunarlightIdToken, lunarlight_id_token_free, lunarlight_id_token_verified,
    lunarlight_webhook_check_bot_framework, lunarlight_webhook_check_id_token,
    lunarlight_webhook_screen_id_token,
};
#[cfg(feature = "webhook-sign")]
use lunarlight_c::webhook::sign::lunarlight_webhook_sign;
use lunarlight_c::webhook::{
    LunarlightOnceTask, LunarlightVerified, lunarlight_once_task_answer, lunarlight_once_task_free,
    lunarlight_once_task_question, lunarlight_verified_free, lunarlight_verified_once,
    lunarlight_verified_proven, lunarlight_webhook_vendors, lunarlight_webhook_verify,
    lunarlight_webhook_verify_token,
};

use super::{Asking, Failure, Owned, Step, called, stepped, text};

/// A delivery that is its vendor's.
pub struct Verified(pub Owned<LunarlightVerified>);

impl Verified {
    fn made(made: Option<Box<LunarlightVerified>>) -> Self {
        Self(Owned::new(made, lunarlight_verified_free))
    }

    pub fn proven(&self) -> String {
        text(
            called(|out, failure| lunarlight_verified_proven(self.0.lent(), out, failure)).unwrap(),
        )
    }

    pub fn once(&self, until: &str) -> Step<Self> {
        stepped(
            |out, task, failure| {
                // SAFETY: the instant is lent for the call.
                unsafe {
                    lunarlight_verified_once(
                        self.0.lent(),
                        until.as_ptr(),
                        until.len(),
                        out,
                        task,
                        failure,
                    )
                }
            },
            |task, out, failure| lunarlight_once_task_question(task, out, failure),
            Self::made,
        )
    }
}

impl Asking for Verified {
    type Handle = LunarlightOnceTask;

    fn answer(task: Box<LunarlightOnceTask>, answer: &str) -> Step<Self> {
        stepped(
            |out, next, failure| {
                // SAFETY: the answer is lent for the call, which takes the
                // task.
                unsafe {
                    lunarlight_once_task_answer(
                        Some(task),
                        answer.as_ptr(),
                        answer.len(),
                        out,
                        next,
                        failure,
                    )
                }
            },
            |task, out, failure| lunarlight_once_task_question(task, out, failure),
            Self::made,
        )
    }

    fn free(task: Box<LunarlightOnceTask>) {
        lunarlight_once_task_free(Some(task));
    }
}

pub fn vendors() -> String {
    text(called(|out, failure| lunarlight_webhook_vendors(out, failure)).unwrap())
}

pub fn verify(request: &str, body: &[u8]) -> Result<Verified, Failure> {
    called(|out, failure| {
        // SAFETY: both are lent for the call.
        unsafe {
            lunarlight_webhook_verify(
                request.as_ptr(),
                request.len(),
                body.as_ptr(),
                body.len(),
                out,
                failure,
            )
        }
    })
    .map(Verified::made)
}

pub fn verify_token(request: &str) -> Result<Verified, Failure> {
    called(|out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_webhook_verify_token(request.as_ptr(), request.len(), out, failure) }
    })
    .map(Verified::made)
}

/// An ID token that was checked.
#[cfg(feature = "webhook-id-token")]
pub struct IdToken(pub Owned<LunarlightIdToken>);

#[cfg(feature = "webhook-id-token")]
impl IdToken {
    pub fn verified(&self) -> Verified {
        let verified =
            called(|out, failure| lunarlight_id_token_verified(self.0.lent(), out, failure));
        Verified::made(verified.unwrap())
    }
}

#[cfg(feature = "webhook-id-token")]
pub fn check_id_token(request: &str) -> Result<IdToken, Failure> {
    called(|out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_webhook_check_id_token(request.as_ptr(), request.len(), out, failure) }
    })
    .map(|made| IdToken(Owned::new(made, lunarlight_id_token_free)))
}

#[cfg(feature = "webhook-id-token")]
pub fn check_bot_framework(request: &str) -> Result<IdToken, Failure> {
    called(|out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe {
            lunarlight_webhook_check_bot_framework(request.as_ptr(), request.len(), out, failure)
        }
    })
    .map(|made| IdToken(Owned::new(made, lunarlight_id_token_free)))
}

#[cfg(feature = "webhook-id-token")]
pub fn screen_id_token(request: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_webhook_screen_id_token(request.as_ptr(), request.len(), out, failure) }
    })
    .map(text)
}

#[cfg(feature = "webhook-sign")]
pub fn sign(request: &str, body: &[u8]) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: both are lent for the call.
        unsafe {
            lunarlight_webhook_sign(
                request.as_ptr(),
                request.len(),
                body.as_ptr(),
                body.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}
