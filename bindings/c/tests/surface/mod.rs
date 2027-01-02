//! The bridge's surface, answered through the C ABI: each function and
//! handle the bridge's vector runners name, written over the library's
//! functions as a C caller calls them. A text is lent as its pointer and
//! its length, an answer is read back from the buffer or the handle the
//! library wrote and freed as a C caller frees it, and a failure is read
//! from the `LunarlightFailure` it wrote.

#![allow(
    dead_code,
    reason = "each test crate names the part of the surface it calls"
)]

#[cfg(feature = "cassette")]
pub mod cassette;
#[cfg(feature = "cloudevents")]
pub mod cloudevents;
#[cfg(feature = "doctor")]
pub mod doctor;
#[cfg(feature = "egress")]
pub mod egress;
#[cfg(feature = "hls")]
pub mod hls;
#[cfg(feature = "http")]
pub mod http;
#[cfg(feature = "locale")]
pub mod locale;
#[cfg(feature = "messageformat")]
pub mod messageformat;
#[cfg(feature = "openid")]
pub mod openid;
#[cfg(feature = "problem")]
pub mod problem;
#[cfg(feature = "redact")]
pub mod redact;
#[cfg(feature = "schedule")]
pub mod schedule;
#[cfg(feature = "secret")]
pub mod secret;
#[cfg(feature = "session")]
pub mod session;
#[cfg(feature = "statement")]
pub mod statement;
#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
pub mod task;
#[cfg(feature = "token")]
pub mod token;
#[cfg(feature = "trace")]
pub mod trace;
#[cfg(feature = "webauthn")]
pub mod webauthn;
#[cfg(feature = "webhook")]
pub mod webhook;

#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
pub use task::{Step, stepped};

use std::mem::MaybeUninit;
use std::{slice, str};

pub use lunarlight_bridge::Failure;
#[cfg(any(feature = "schedule", feature = "secret", feature = "webauthn"))]
pub use lunarlight_bridge::Instant;
use lunarlight_c::abi::{lunarlight_buffer_free, lunarlight_failure_free};
use lunarlight_c::{LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr};

/// A call's out-parameter, as a C caller declares one: written by the call
/// where it is done, and read by no one before.
pub type Out<T> = MaybeUninit<T>;

/// What a call that answers through `out` comes to: its answer where it is
/// done, or the failure it wrote.
pub fn called<T>(
    call: impl FnOnce(Option<&mut Out<T>>, Option<&mut Out<LunarlightFailure>>) -> LunarlightStatus,
) -> Result<T, Failure> {
    let mut out = Out::uninit();
    let mut failure = Out::uninit();
    match call(Some(&mut out), Some(&mut failure)) {
        // SAFETY: a call that is done wrote its answer.
        LunarlightStatus::Done => Ok(unsafe { out.assume_init() }),
        // SAFETY: a call that failed wrote its failure.
        LunarlightStatus::Failed => Err(failed(unsafe { failure.assume_init() })),
        LunarlightStatus::Asks => panic!("a call that answers through one pointer asked"),
    }
}

/// What a call that answers nothing but its status comes to.
pub fn checked(
    call: impl FnOnce(Option<&mut Out<LunarlightFailure>>) -> LunarlightStatus,
) -> Result<(), Failure> {
    called(|out: Option<&mut Out<()>>, failure| {
        let status = call(failure);
        if let (LunarlightStatus::Done, Some(out)) = (status, out) {
            out.write(());
        }
        status
    })
}

/// The failure the library wrote, read and freed as a C caller does.
pub fn failed(mut failure: LunarlightFailure) -> Failure {
    let kind = kept(failure.kind);
    let message = String::from_utf8(read(&failure.message)).unwrap();
    let detail = serde_json::from_slice(&read(&failure.detail)).unwrap();
    // SAFETY: the failure is the library's, and nothing reads it after.
    unsafe { lunarlight_failure_free(Some(&mut failure)) };
    // What a C caller is handed holds no engine's error to explain, which
    // the bridge's failures leave out of what they compare.
    Failure {
        detail,
        ..Failure::new(kind, message)
    }
}

/// The text the library keeps for as long as it lives, such as a kind.
pub fn kept(text: LunarlightStr) -> &'static str {
    // SAFETY: the library keeps the text it hands over as a `LunarlightStr`
    // for as long as it lives, or, for a question, for as long as its task,
    // which every caller of this copies before it answers the task.
    let bytes = unsafe { slice::from_raw_parts(text.ptr, text.len) };
    str::from_utf8(bytes).unwrap()
}

/// The bytes of `buffer`, which it still holds.
fn read(buffer: &LunarlightBuffer) -> Vec<u8> {
    assert!(!buffer.ptr.is_null(), "the buffer holds nothing");
    // SAFETY: a buffer the library handed over holds `len` bytes at `ptr`.
    unsafe { slice::from_raw_parts(buffer.ptr, buffer.len) }.to_vec()
}

/// The bytes the library handed over in `buffer`, which is freed, or none
/// where it holds nothing.
pub fn bytes_or_none(buffer: LunarlightBuffer) -> Option<Vec<u8>> {
    Some(buffer).filter(|held| !held.ptr.is_null()).map(|held| {
        let bytes = read(&held);
        // SAFETY: the buffer is the library's, and nothing reads it after.
        unsafe { lunarlight_buffer_free(held.ptr, held.len) };
        bytes
    })
}

/// The bytes the library handed over in `buffer`, which is freed.
pub fn bytes(buffer: LunarlightBuffer) -> Vec<u8> {
    bytes_or_none(buffer).unwrap()
}

/// The text the library handed over in `buffer`, which is freed.
pub fn text(buffer: LunarlightBuffer) -> String {
    String::from_utf8(bytes(buffer)).unwrap()
}

/// The text the library handed over in `buffer`, which is freed, or none.
pub fn text_or_none(buffer: LunarlightBuffer) -> Option<String> {
    bytes_or_none(buffer).map(|bytes| String::from_utf8(bytes).unwrap())
}

/// A handle the library handed over, which a call that is done writes.
pub fn handle<H>(handle: Option<Box<H>>) -> Box<H> {
    handle.expect("a call that is done hands its handle over")
}

/// A handle the library handed over, freed by its own `_free` when it is
/// dropped, as a C caller frees it.
pub struct Owned<H> {
    handle: Option<Box<H>>,
    free: extern "C" fn(Option<Box<H>>),
}

impl<H> Owned<H> {
    /// `handle`, freed by `free`.
    pub fn new(handle: Option<Box<H>>, free: extern "C" fn(Option<Box<H>>)) -> Self {
        Self {
            handle: Some(self::handle(handle)),
            free,
        }
    }

    /// The handle, lent to a call.
    pub fn lent(&self) -> Option<&H> {
        self.handle.as_deref()
    }

    /// The handle, lent to a call that changes it.
    pub fn lent_mut(&mut self) -> Option<&mut H> {
        self.handle.as_deref_mut()
    }
}

impl<H> Drop for Owned<H> {
    fn drop(&mut self) {
        (self.free)(self.handle.take());
    }
}
