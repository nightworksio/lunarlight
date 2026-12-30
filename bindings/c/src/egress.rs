//! `egress`'s address check, over the bridge's `egress` module, whose doc
//! writes the policy, the dial, the handshake and what each answers.
//!
//! A policy is made once, `lunarlight_egress_new`, and judges each dial
//! and each WebSocket's handshake. Where it looks a name up, it answers
//! `ASKS` with a task whose question asks the host's resolver, and
//! `lunarlight_task_answer` takes the task on with what the resolver
//! answered.
//!
//! `lunarlight_egress_ranges` answers the ranges a policy refuses as
//! internal, for a host to show or to write into a firewall.

use std::mem::MaybeUninit;

use lunarlight_bridge::egress::{Egress, internal_ranges};

use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, called, handed,
    handle, held, place, secrets, text,
};
use crate::secret::LunarlightSecrets;
use crate::task::{self, LunarlightTask};

/// A policy of where a connection may be made.
pub struct LunarlightEgress(Egress, Broken);

handle!(LunarlightEgress(Egress));

/// The policy the JSON at `policy` writes.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_egress_new(
    policy: *const u8,
    policy_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightEgress>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `policy_len` bytes at `policy`.
        let policy = unsafe { text(policy, policy_len) }?;
        Ok(handed(out, LunarlightEgress::of(Egress::new(policy)?)))
    })
}

/// The dial the JSON at `dial` writes, as the policy lets it be made:
/// `DONE` with `{ "host", "addresses" }` written to `out`, or `ASKS` with
/// the task that waits for the host's resolver written to `task`. `secrets`
/// are those the host writes once the connection is open, lent for the call:
/// a dial that would take one where it is not bound to is refused with kind
/// `misdirected`, before a name is looked up. A plain dial writes them once it
/// is secured, unless its `cleartext` says that it writes them before. A host
/// that writes one before TLS starts without saying so is not caught: refusing
/// every plain dial would refuse `STARTTLS` with it.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_egress_dialing(
    egress: Option<&LunarlightEgress>,
    dial: *const u8,
    dial_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    task: Option<&mut MaybeUninit<Option<Box<LunarlightTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let task = place(task)?;
        let egress = held(egress, "the policy")?;
        // SAFETY: the caller lends `dial_len` bytes at `dial`.
        let dial = unsafe { text(dial, dial_len) }?;
        // SAFETY: the caller lends the handles of `secrets`.
        let secrets = unsafe { self::secrets(secrets) }?;
        task::stepped(out, task, || egress.0.dialing(dial, &secrets))
    })
}

/// The WebSocket's handshake the JSON at `handshake` writes, as the policy
/// lets it be sent, each secret of its URL and its headers the one at its
/// place among the handles of `secrets`, which are lent for the call:
/// `DONE` with `{ "url", "addresses" }` written to `out`, the URL plain or
/// in pieces with each secret by its place, or `ASKS` with the task that
/// waits for the host's resolver written to `task`. One that carries a secret
/// bound to other hosts is refused with kind `misdirected`, before a name is
/// looked up.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_egress_opening(
    egress: Option<&LunarlightEgress>,
    handshake: *const u8,
    handshake_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    task: Option<&mut MaybeUninit<Option<Box<LunarlightTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let task = place(task)?;
        let egress = held(egress, "the policy")?;
        // SAFETY: the caller lends `handshake_len` bytes at `handshake`.
        let handshake = unsafe { text(handshake, handshake_len) }?;
        // SAFETY: the caller lends the handles of `secrets`.
        let secrets = unsafe { self::secrets(secrets) }?;
        task::stepped(out, task, || egress.0.opening(handshake, &secrets))
    })
}

/// The ranges a policy refuses as internal, a JSON list of texts in CIDR
/// notation, in the order of their addresses. An address is judged by
/// `lunarlight_egress_dialing` and not by this list, as an IPv6 address
/// that carries an IPv4 one is judged by the IPv4 one.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_egress_ranges(
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        Ok(answered(out, internal_ranges()))
    })
}

/// Frees `egress`. A null `egress` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_egress_free(egress: Option<Box<LunarlightEgress>>) {
    drop(egress);
}
