//! The bridge's `webhook` module, through the C ABI.

use std::rc::Rc;

#[cfg(feature = "webhook-id-token")]
use lunarlight_c::webhook::id_token::{
    LunarlightIdToken, lunarlight_id_token_free, lunarlight_id_token_verified,
    lunarlight_webhook_bot_framework_endorsement, lunarlight_webhook_check_bot_framework,
    lunarlight_webhook_check_id_token, lunarlight_webhook_screen_id_token,
};
#[cfg(feature = "webhook-sign")]
use lunarlight_c::webhook::sign::lunarlight_webhook_sign;
use lunarlight_c::webhook::{
    LunarlightVerified, lunarlight_verified_free, lunarlight_verified_once,
    lunarlight_verified_proven, lunarlight_verified_release, lunarlight_webhook_vendors,
    lunarlight_webhook_verify, lunarlight_webhook_verify_token,
};

use super::secret::{Secret, handles, lent};
use super::{Failure, Owned, Step, called, stepped, text};

/// A delivery that is its vendor's. Accepting it once answers what it
/// proves, and the host keeps the handle it lent, so the delivery accepted
/// is the one handle, shared.
#[derive(Clone)]
pub struct Verified(pub Rc<Owned<LunarlightVerified>>);

impl Verified {
    fn made(made: Option<Box<LunarlightVerified>>) -> Self {
        Self(Rc::new(Owned::new(made, lunarlight_verified_free)))
    }

    pub fn proven(&self) -> String {
        text(
            called(|out, failure| lunarlight_verified_proven(self.0.lent(), out, failure)).unwrap(),
        )
    }

    pub fn once(&self, until: &str) -> Step<Self> {
        let accepted = self.clone();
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
            move |proven| {
                assert_eq!(proven, accepted.proven(), "once answers what it proves");
                accepted
            },
        )
    }

    pub fn release(&self) -> Step<()> {
        stepped(
            |out, task, failure| lunarlight_verified_release(self.0.lent(), out, task, failure),
            |released| assert_eq!(released, "null", "a release answers null"),
        )
    }
}

pub fn vendors() -> String {
    text(called(|out, failure| lunarlight_webhook_vendors(out, failure)).unwrap())
}

pub fn verify(request: &str, body: &[u8], secrets: &[&Secret]) -> Result<Verified, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request, the body and the handles are lent for the
        // call.
        unsafe {
            lunarlight_webhook_verify(
                request.as_ptr(),
                request.len(),
                body.as_ptr(),
                body.len(),
                lent(&handles),
                out,
                failure,
            )
        }
    })
    .map(Verified::made)
}

pub fn verify_token(request: &str, secrets: &[&Secret]) -> Result<Verified, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_webhook_verify_token(
                request.as_ptr(),
                request.len(),
                lent(&handles),
                out,
                failure,
            )
        }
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
pub fn check_id_token(request: &str, secrets: &[&Secret]) -> Result<IdToken, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_webhook_check_id_token(
                request.as_ptr(),
                request.len(),
                lent(&handles),
                out,
                failure,
            )
        }
    })
    .map(|made| IdToken(Owned::new(made, lunarlight_id_token_free)))
}

#[cfg(feature = "webhook-id-token")]
pub fn check_bot_framework(request: &str, secrets: &[&Secret]) -> Result<IdToken, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_webhook_check_bot_framework(
                request.as_ptr(),
                request.len(),
                lent(&handles),
                out,
                failure,
            )
        }
    })
    .map(|made| IdToken(Owned::new(made, lunarlight_id_token_free)))
}

#[cfg(feature = "webhook-id-token")]
pub fn bot_framework_endorsement(jwks: &[u8], channel: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the key set and the channel are lent for the call.
        unsafe {
            lunarlight_webhook_bot_framework_endorsement(
                jwks.as_ptr(),
                jwks.len(),
                channel.as_ptr(),
                channel.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}

#[cfg(feature = "webhook-id-token")]
pub fn screen_id_token(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_webhook_screen_id_token(
                request.as_ptr(),
                request.len(),
                lent(&handles),
                out,
                failure,
            )
        }
    })
    .map(text)
}

#[cfg(feature = "webhook-sign")]
pub fn sign(request: &str, body: &[u8], secrets: &[&Secret]) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request, the body and the handles are lent for the
        // call.
        unsafe {
            lunarlight_webhook_sign(
                request.as_ptr(),
                request.len(),
                body.as_ptr(),
                body.len(),
                lent(&handles),
                out,
                failure,
            )
        }
    })
    .map(text)
}
