//! A secret's value, held as a handle: the bridge's, and the one way a
//! secret crosses into the library.
//!
//! The value is the library's, in memory it writes 0 over when the handle
//! is freed, and a host that holds the handle in place of the bytes holds
//! nothing a printer of its own can show. It leaves only through
//! [`lunarlight_secret_expose`], so every place it does is found by that
//! name. A secret is bytes, as a key that is no text is; its name, which
//! is shown wherever its value would be, is text. A call that takes
//! secrets is lent a list of handles, and its JSON names each by its
//! place in the list. A call that answers credentials it made hands them
//! over the same way, as handles: one alone, or a
//! [`LunarlightSecretList`] the host takes each from by its place.
//!
//! The hosts a secret is bound to are no secret, and are read as text: a
//! host whose secrets hold their own binding asks what a list of hosts
//! says and which host a request goes to, so every language takes and
//! refuses the same entries. It says them of the handle as well
//! ([`lunarlight_secret_bound_to`]), so that whatever answers that a
//! connection may be made refuses one that would take the secret elsewhere.

use std::mem::MaybeUninit;

use lunarlight_bridge::secret::{self, Secret};

#[cfg(any(feature = "redact", feature = "session", feature = "token"))]
use crate::abi::held;
use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, answered_or_none,
    boundary, handed, handle, told,
};

/// A secret's value, with the name its configuration gives it where it has
/// one.
pub struct LunarlightSecret(pub(crate) Secret, Broken);

handle!(LunarlightSecret(Secret));

/// Secrets the library answered, in their order: what a redactor takes
/// out of a text, or a value's spellings. The host takes each as a handle
/// of its own with [`lunarlight_secret_list_secret`], and frees the list.
#[cfg(any(feature = "redact", feature = "session", feature = "token"))]
pub struct LunarlightSecretList(pub(crate) Vec<Secret>, Broken);

#[cfg(any(feature = "redact", feature = "session", feature = "token"))]
handle!(LunarlightSecretList(Vec<Secret>));

/// Hands `answer` over: its JSON where `out` points, and the secrets it
/// names by their places as a list where `secrets` points, each of which
/// `boundary!` found a place at. The host takes each secret as a handle of its own with
/// [`lunarlight_secret_list_secret`], and frees the list.
#[cfg(any(feature = "session", feature = "token"))]
pub(crate) fn made(
    out: &mut MaybeUninit<LunarlightBuffer>,
    secrets: &mut MaybeUninit<Option<Box<LunarlightSecretList>>>,
    answer: secret::Answer,
) -> LunarlightStatus {
    let (json, held) = answer.into_parts();
    let _done = handed(secrets, LunarlightSecretList::of(held));
    answered(out, json)
}

/// Secrets a call is lent, in the order its JSON names them by their
/// places, the first being 0: `len` handles at `ptr`, each one the library
/// handed over. A list of length 0 is none, whatever `ptr` is.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct LunarlightSecrets {
    /// The first handle.
    pub ptr: *const *const LunarlightSecret,
    /// How many handles there are.
    pub len: usize,
}

/// The secret whose value is the `value_len` bytes at `value`, named by the
/// text at `name` where `name` is not null: the name is shown wherever the
/// value would be, so it is never a part of the secret itself.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_secret_new(
    value: *const u8,
    value_len: usize,
    name: *const u8,
    name_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightSecret>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[bytes(value, value_len), text_or_none(name, name_len)] => {
        Ok(handed(out, LunarlightSecret::of(Secret::new(value, name))))
    })
}

/// The same secret, which expires `expires` milliseconds after the Unix
/// epoch, handed as a handle of its own: `secret` is still the host's
/// after. An invalid date's time, `NaN`, is the last instant there is. When
/// it expires is no secret: values learned hold such a secret until it can
/// no longer be valid.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_secret_with_expires(
    secret: Option<&LunarlightSecret>,
    expires: f64,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightSecret>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[secret "the secret"] => {
        Ok(handed(
            out,
            LunarlightSecret::of(secret.0.clone().with_expires(expires)),
        ))
    })
}

/// The same secret, sent only to the hosts the JSON list of texts at `hosts`
/// writes, over plain `http` too where `plain`, handed as a handle of its
/// own: `secret` is still the host's after. A secret bound before goes only
/// where both let it, and one bound to no hosts goes nowhere. An entry that is
/// no host on its own is refused as `lunarlight_secret_hosts` refuses it.
///
/// A host binds each handle it lends as its own secret is bound: a call that
/// says a connection may be made or a request sent refuses, with kind
/// `misdirected`, one that would take the secret anywhere else.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_secret_bound_to(
    secret: Option<&LunarlightSecret>,
    hosts: *const u8,
    hosts_len: usize,
    plain: bool,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightSecret>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[secret "the secret"], read[text(hosts, hosts_len)] => {
        let bound = secret.0.clone().bound_to_listed(hosts, plain)?;
        Ok(handed(out, LunarlightSecret::of(bound)))
    })
}

/// What the configuration calls the secret, or the buffer that holds
/// nothing where it has no name.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_secret_name(
    secret: Option<&LunarlightSecret>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[secret "the secret"] => {
        Ok(answered_or_none(out, secret.0.name()))
    })
}

/// The hosts the secret is bound to, `{ "hosts", "plain" }`, `plain` whether
/// it goes to them over plain `http` too, or the buffer that holds nothing
/// where it is bound to none. A host that is handed a secret holds its own to
/// the same hosts.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_secret_bound(
    secret: Option<&LunarlightSecret>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[secret "the secret"] => {
        Ok(answered_or_none(out, secret.0.bound_written()))
    })
}

/// The value, for the code that sends it and nothing else: whatever is done
/// with what it answers, writing it to a log included, is done by a caller
/// that wrote `expose`. Freeing the buffer writes 0 over it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_secret_expose(
    secret: Option<&LunarlightSecret>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[secret "the secret"] => {
        Ok(answered(out, secret.0.expose()))
    })
}

/// How the secret is shown wherever its value would be:
/// `[REDACTED:NAME]`, or `[REDACTED]` where it has no name.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_secret_redacted(
    secret: Option<&LunarlightSecret>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[secret "the secret"] => {
        Ok(answered(out, secret.0.redacted()))
    })
}

/// Whether `secret` and `other` have the same name, the same value, the same
/// expiry and the same hosts. The values are compared in time that does not
/// depend on where they differ, so the time taken says nothing of either.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_secret_same(
    secret: Option<&LunarlightSecret>,
    other: Option<&LunarlightSecret>,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[secret "the secret", other "the other secret"] => {
        Ok(told(out, secret.0.same(&other.0)))
    })
}

/// The hosts a secret is bound to, which the JSON list of texts at `hosts`
/// writes, each once in the form it is matched in, as a JSON list: the
/// names, then the addresses. An entry that is no host on its own is a
/// failure of kind `not_a_host`, whose detail says where the entry stands
/// as `place`, the first being 1, the name of its fault as `reason`, and
/// the byte of the entry the fault is at as `at`. Its message says the
/// same and nothing of the entry, which may be a URL that carries a
/// credential.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_secret_hosts(
    hosts: *const u8,
    hosts_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(hosts, hosts_len)] => {
        Ok(answered(out, secret::listed(hosts)?))
    })
}

/// The host the text at `host` names, in the form it is matched in, as the
/// host of a request's URL is read before a bound secret is sent to it, or
/// the buffer that holds nothing where the text is written neither as a
/// host name nor as an address is: a host on no list, which a bound secret
/// does not go to.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_secret_host(
    host: *const u8,
    host_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(host, host_len)] => {
        Ok(answered_or_none(out, secret::host(host)))
    })
}

/// Frees `_secret`, writing 0 over its value. A null `_secret` is nothing to
/// free.
/// The handle is dropped as the call ends, which frees it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_secret_free(_secret: Option<Box<LunarlightSecret>>) {}

/// How many secrets the list holds.
#[cfg(any(feature = "redact", feature = "session", feature = "token"))]
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_secret_list_len(
    list: Option<&LunarlightSecretList>,
    out: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        Ok(told(out, held(list, "the list")?.0.len()))
    })
}

/// The secret the list holds at `place`, the first being 0, as a handle of
/// the host's own, which it frees.
#[cfg(any(feature = "redact", feature = "session", feature = "token"))]
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_secret_list_secret(
    list: Option<&LunarlightSecretList>,
    place: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightSecret>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[list "the list"] => {
        let secret = list.0.get(place).ok_or_else(|| nowhere(place))?;
        Ok(handed(out, LunarlightSecret::of(secret.clone())))
    })
}

/// That a list holds no secret at `place`.
#[cfg(any(feature = "redact", feature = "session", feature = "token"))]
#[cold]
fn nowhere(place: usize) -> lunarlight_bridge::Failure {
    lunarlight_bridge::Failure::new(
        lunarlight_bridge::Failure::REQUEST,
        format_args!("the list holds no secret at {place}"),
    )
}

/// Frees `_list` and each secret it holds, writing 0 over each value. A
/// null `_list` is nothing to free.
/// The handle is dropped as the call ends, which frees it.
#[cfg(any(feature = "redact", feature = "session", feature = "token"))]
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_secret_list_free(_list: Option<Box<LunarlightSecretList>>) {}
