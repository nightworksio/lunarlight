//! The token Microsoft's Bot Framework sends with an activity, checked
//! under the framework's rules, in a build with `webhook-id-token`, over
//! the bridge's `webhook` module, whose doc writes the request and every
//! answer. The bearer token is lent as a secret handle, which the request
//! names by its place among the handles of `secrets`, and a token that was
//! checked is `openid`'s `LunarlightIdToken`.

use std::mem::MaybeUninit;

use lunarlight_bridge::webhook;

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, boundary, handed,
};
use crate::openid::LunarlightIdToken;
use crate::secret::LunarlightSecret;

/// Checks the token Microsoft's Bot Framework sent with the delivery the
/// JSON at `request` describes, whose headers' secrets it names among
/// `secrets`, under the rules of its cloud for its bot, with the keys of
/// its set endorsed for its channel.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_check_bot_framework(
    request: *const u8,
    request_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightIdToken>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(request, request_len), secrets(secrets, secrets_len)] => {
        let token = webhook::check_bot_framework(request, &secrets)?;
        Ok(handed(out, LunarlightIdToken::of(token)))
    })
}

/// The ids of the keys of the Bot Framework's key set at `jwks`, as it
/// publishes them, endorsed for the channel named at `channel`, and of
/// those passed over, as JSON: `{ "endorsed", "passed_over" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_bot_framework_endorsement(
    jwks: *const u8,
    jwks_len: usize,
    channel: *const u8,
    channel_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[bytes(jwks, jwks_len), text(channel, channel_len)] => {
        Ok(answered(
            out,
            webhook::bot_framework_endorsement(jwks, channel)?,
        ))
    })
}

/// Checks that the Bot Framework has a cloud named at `name`, `public` or
/// `us_government`: `DONE` where it has, for a host that refuses a bot of
/// another as it is made, and a failure of kind `request` where it has
/// not, in the words a delivery naming it is refused in.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_webhook_bot_framework_cloud(
    name: *const u8,
    name_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, read[text(name, name_len)] => {
        webhook::bot_framework_cloud(name)?;
        Ok(LunarlightStatus::Done)
    })
}
