//! `secret.expose`, exported by hand, so that what it answers is wiped.
//!
//! The host copies a list a call answers out of the component's memory,
//! then calls the function's post-return, which frees it. wit-bindgen's
//! post-return frees the bytes as they are, and a credential would stay in
//! freed memory for the life of the instance. `lunarlight-wit` leaves
//! `expose` out of what wit-bindgen exports, and this exports it with a
//! post-return that writes zeros over the bytes first.

use lunarlight_wit::Held;
use lunarlight_wit::bindings::exports::nightworksio::lunarlight::secret::SecretBorrow;

use crate::answered::{Answered, answer, taken, wipe};

/// `[method]secret.expose`: the value of the secret the host lends, left
/// for the host to copy.
///
/// # Safety
///
/// `secret` is the representation of a `secret` the host lends for the
/// call, as the canonical ABI passes a borrow of a resource the component
/// exports.
#[unsafe(export_name = "nightworksio:lunarlight/secret@0.1.0#[method]secret.expose")]
unsafe extern "C" fn expose(secret: *const u8) -> *mut Answered {
    wit_bindgen::rt::run_ctors_once();
    // SAFETY: the host lends `secret` for this call, the representation of
    // a handle of the `secret` resource the component exports.
    let lent = unsafe { SecretBorrow::lift(secret) };
    answer(lent.get::<Held>().exposed())
}

/// What runs once the host has copied what [`expose`] answered: zeros are
/// written over it, and it is freed.
///
/// # Safety
///
/// `answered` is what [`expose`] answered, which the host hands back once.
#[unsafe(export_name = "cabi_post_nightworksio:lunarlight/secret@0.1.0#[method]secret.expose")]
unsafe extern "C" fn exposed(answered: *mut Answered) {
    // SAFETY: the host hands back what `expose` answered, once.
    let mut value = unsafe { taken(answered) };
    wipe(&mut value);
}
