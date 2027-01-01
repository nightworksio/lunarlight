//! The bridge's `openid` module, through the C ABI.

#[cfg(feature = "webhook-id-token")]
use lunarlight_c::openid::lunarlight_id_token_verified;
use lunarlight_c::openid::{
    LunarlightIdToken, lunarlight_id_token_free, lunarlight_id_token_id, lunarlight_openid_check,
    lunarlight_openid_screen,
};

use super::secret::{Secret, handles};
use super::{Failure, Owned, called, text};

/// An ID token that was checked.
pub struct IdToken(pub Owned<LunarlightIdToken>);

impl IdToken {
    pub fn made(made: Option<Box<LunarlightIdToken>>) -> Self {
        Self(Owned::new(made, lunarlight_id_token_free))
    }

    pub fn id(&self) -> String {
        text(called(|out, failure| lunarlight_id_token_id(self.0.lent(), out, failure)).unwrap())
    }

    #[cfg(feature = "webhook-id-token")]
    pub fn verified(&self) -> super::webhook::Verified {
        let verified =
            called(|out, failure| lunarlight_id_token_verified(self.0.lent(), out, failure));
        super::webhook::Verified::made(verified.unwrap())
    }
}

pub fn check(request: &str, secrets: &[&Secret]) -> Result<IdToken, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_openid_check(
                request.as_ptr(),
                request.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(IdToken::made)
}

pub fn screen(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let handles = handles(secrets);
    called(|out, failure| {
        // SAFETY: the request and the handles are lent for the call.
        unsafe {
            lunarlight_openid_screen(
                request.as_ptr(),
                request.len(),
                handles.as_ptr(),
                handles.len(),
                out,
                failure,
            )
        }
    })
    .map(text)
}
