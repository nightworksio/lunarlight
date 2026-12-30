//! What crosses the boundary, and the few places that read or free what a
//! pointer says.
//!
//! A host lends its input as a pointer and a length, which the library
//! reads for the call alone. The library answers through out-parameters:
//! a [`LunarlightBuffer`] the host frees with [`lunarlight_buffer_free`], a
//! handle it frees with the handle's own `_free`, a number, a flag, or a
//! [`LunarlightStr`] it reads and never frees. Every function answers a
//! [`LunarlightStatus`], and writes why it failed into a
//! [`LunarlightFailure`] where it is handed one.

use std::mem::{MaybeUninit, offset_of};
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
use std::ops::{Deref, DerefMut};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_bridge::Failure;
#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "openid",
    feature = "redact",
    feature = "session",
    feature = "token",
    feature = "webhook"
))]
use lunarlight_bridge::secret::Secret;
use zeroize::Zeroize;

#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "openid",
    feature = "redact",
    feature = "session",
    feature = "token",
    feature = "webhook"
))]
use crate::secret::{LunarlightSecret, LunarlightSecrets};

/// What a call comes to.
#[repr(C)]
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LunarlightStatus {
    /// It answered, through its out-parameters.
    Done = 0,
    /// It failed, and wrote why into the failure it was handed, where it
    /// was handed one. Its out-parameters are as they were.
    Failed = 1,
    /// It asks the host a question, through the task it wrote, and goes on
    /// when the task is answered.
    Asks = 2,
}

/// Bytes the library hands over, which the host gives back with
/// [`lunarlight_buffer_free`]. A buffer whose `ptr` is null holds nothing:
/// an answer that may be absent is absent, and an empty answer is a buffer
/// of length 0 whose `ptr` is not null.
#[repr(C)]
pub struct LunarlightBuffer {
    /// The first byte.
    pub ptr: *mut u8,
    /// How many bytes there are.
    pub len: usize,
}

impl LunarlightBuffer {
    /// The buffer that holds nothing.
    pub(crate) const NONE: Self = Self {
        ptr: ptr::null_mut(),
        len: 0,
    };

    /// `bytes`, handed over: the host gives them back to be freed.
    fn of(bytes: Vec<u8>) -> Self {
        let held = Box::into_raw(bytes.into_boxed_slice());
        Self {
            ptr: held.cast(),
            len: held.len(),
        }
    }
}

/// Text the library keeps, which the host reads and never frees: a name of
/// every language's, such as a failure's kind, which lasts as long as the
/// library, or a task's question, which lasts as long as its task.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct LunarlightStr {
    /// The first byte of the UTF-8.
    pub ptr: *const u8,
    /// How many bytes there are.
    pub len: usize,
}

impl LunarlightStr {
    /// `text`, kept by the library for as long as it lives. A name read
    /// from a handle is no such text, and the compiler refuses it here, so
    /// no host is handed a pointer that dangles once the handle is freed.
    pub(crate) const fn of(text: &'static str) -> Self {
        Self::lent(text)
    }

    /// `text`, which lasts as long as what it is borrowed from: the one
    /// caller, `lunarlight_task_question`, says the host's copy lasts as
    /// long as the task.
    pub(crate) const fn lent(text: &str) -> Self {
        Self {
            ptr: text.as_ptr(),
            len: text.len(),
        }
    }
}

/// Why a call failed: its kind, the name every language shares; its
/// message, which names no secret it was given; its detail, a JSON object
/// of what else it says by name, empty for most; and what the engine's
/// error said in no language, where it is said by a message of its
/// catalog. The host frees the message, the detail and what was said with
/// [`lunarlight_failure_free`].
///
/// A failure is written over without being read, as every out-parameter
/// is, so a host frees what one held before it hands it to another call.
#[repr(C)]
pub struct LunarlightFailure {
    /// The kind, which the library keeps.
    pub kind: LunarlightStr,
    /// What went wrong, in words.
    pub message: LunarlightBuffer,
    /// What else it says, as a JSON object.
    pub detail: LunarlightBuffer,
    /// What the engine's error said in no language, as a JSON object,
    /// `{"id", "arguments"}`, with each private argument `null`: a host
    /// says it in a language of its own. It holds nothing, its `ptr` null,
    /// where the error is said in words alone.
    pub said: LunarlightBuffer,
}

// The layout a host that reads a failure out of the library's memory, as
// Go and the JVM do of the module, holds it to, in words of a pointer's
// bytes, as layout.json writes it: a change of it fails the build of every
// target, wasm32 among them, until the table and the hosts change with it.
const _: () = {
    // Each a count of machine words, written as an array of them so that
    // the build does no arithmetic of its own.
    assert!(size_of::<LunarlightStr>() == size_of::<[usize; 2]>());
    assert!(size_of::<LunarlightBuffer>() == size_of::<[usize; 2]>());
    assert!(offset_of!(LunarlightFailure, kind) == 0);
    assert!(offset_of!(LunarlightFailure, message) == size_of::<[usize; 2]>());
    assert!(offset_of!(LunarlightFailure, detail) == size_of::<[usize; 4]>());
    assert!(offset_of!(LunarlightFailure, said) == size_of::<[usize; 6]>());
    assert!(size_of::<LunarlightFailure>() == size_of::<[usize; 8]>());
};

impl LunarlightFailure {
    /// `failure`, handed over.
    pub(crate) fn of(failure: &Failure) -> Self {
        let detail = serde_json::Value::Object(failure.detail.clone()).to_string();
        let said = failure.said.as_ref().map(|said| said.json());
        Self {
            kind: LunarlightStr::of(failure.kind),
            message: LunarlightBuffer::of(failure.message.clone().into_bytes()),
            detail: LunarlightBuffer::of(detail.into_bytes()),
            said: said.map_or(LunarlightBuffer::NONE, |said| {
                LunarlightBuffer::of(said.into_bytes())
            }),
        }
    }
}

/// The kind of a call that broke off where the library panicked, which no
/// code of it does on purpose: the bridge's [`Failure::FAULT`], which every
/// language shares. It is a fault of the library, never the caller's, and a
/// host reports it as one.
pub const FAULT: &str = Failure::FAULT;

mod hook;
use hook::{Inside, hooked};
#[cfg(test)]
use hook::{inside, quiet};

/// What `work` comes to, as the host is told it: its status, or a failure
/// written into `failure`, where the host hands one. A panic is caught here,
/// at the boundary it cannot cross, and told as a [`FAULT`], and the
/// library's hook writes nothing of it. Each handle `work` was lent through
/// `held` is marked broken by then, as the panic unwound through it.
///
/// Every function of the library is called through it but the `_free`
/// ones, which have no failure to write and drop what they are handed,
/// whose `Drop` panics nowhere in the library. It is public so a
/// crate that adds a C function of its own keeps the same boundary, and so
/// a test of its own binary can panic inside a call, where the hook it is
/// told of panics through is in place before the library's wraps it.
pub fn called(
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
    work: impl FnOnce() -> Result<LunarlightStatus, Failure>,
) -> LunarlightStatus {
    hooked();
    let caught = {
        let _inside = Inside::entered();
        catch_unwind(AssertUnwindSafe(work))
    };
    let failed = match caught {
        Ok(Ok(status)) => return status,
        Ok(Err(failed)) => failed,
        Err(_) => Failure::new(FAULT, Failure::FAULT_SAID),
    };
    if let Some(failure) = failure {
        failure.write(LunarlightFailure::of(&failed));
    }
    LunarlightStatus::Failed
}

/// The body of a C function, written from one line: the rest of it, `work`,
/// called as [`called`] calls it, once it found where each answer named in
/// `place` is written, was lent each handle named in `held`, and in
/// `changed` each it changes, and read each pointer named in `read`. That
/// order is the one of every function, so each tells its host of the first
/// thing it handed wrong in it.
///
/// A name is the parameter's, which it binds to what it reads: `held` and
/// `changed` name each handle beside what a null one is said to be, and
/// `read` names how a pointer is read, `text(ptr, len)`, `bytes(ptr, len)`,
/// `text_or_none(ptr, len)` or `numbers(ptr, len)`, or a list of secrets,
/// `secrets(list)`. Each read is unsafe, and only an `unsafe extern "C" fn`
/// names one: its `# Safety` is what each read's `SAFETY` rests on.
///
/// The signature and its doc are written out beside it, as cbindgen reads
/// the source of the crate and not what a macro writes, and the header is
/// what cbindgen writes.
macro_rules! boundary {
    (@read text($ptr:ident, $len:ident)) => {
        let (ptr, len) = ($ptr, $len);
        // SAFETY: the function's caller lends `len` bytes at `ptr` as its
        // `# Safety` asks, which is what `text` asks.
        let $ptr = unsafe { $crate::abi::text(ptr, len) }?;
    };
    (@read bytes($ptr:ident, $len:ident)) => {
        let (ptr, len) = ($ptr, $len);
        // SAFETY: the function's caller lends `len` bytes at `ptr` as its
        // `# Safety` asks, which is what `bytes` asks.
        let $ptr = unsafe { $crate::abi::bytes(ptr, len) }?;
    };
    (@read text_or_none($ptr:ident, $len:ident)) => {
        let (ptr, len) = ($ptr, $len);
        // SAFETY: the function's caller lends `len` bytes at `ptr`, or a
        // null `ptr`, as its `# Safety` asks, which is what `text_or_none`
        // asks.
        let $ptr = unsafe { $crate::abi::text_or_none(ptr, len) }?;
    };
    (@read numbers($ptr:ident, $len:ident)) => {
        let (ptr, len) = ($ptr, $len);
        // SAFETY: the function's caller lends `len` numbers at `ptr` as its
        // `# Safety` asks, which is what `numbers` asks.
        let $ptr = unsafe { $crate::abi::numbers(ptr, len) }?;
    };
    (@read secrets($list:ident)) => {
        let list = $list;
        // SAFETY: the function's caller lends the handles the list points
        // to as its `# Safety` asks, which is what `secrets` asks.
        let $list = unsafe { $crate::abi::secrets(list) }?;
    };
    (
        $failure:ident
        $(, place[$($out:ident),* $(,)?])?
        $(, held[$($handle:ident $what:literal),* $(,)?])?
        $(, changed[$($changing:ident $said:literal),* $(,)?])?
        $(, read[$($how:ident $lent:tt),* $(,)?])?
        => $work:block
    ) => {
        $crate::abi::called($failure, || {
            $($(let $out = $crate::abi::place($out)?;)*)?
            $($(let $handle = $crate::abi::held($handle, $what)?;)*)?
            $($(let mut $changing = $crate::abi::held($changing, $said)?;)*)?
            $($($crate::abi::boundary!(@read $how $lent);)*)?
            $work
        })
    };
}
pub(crate) use boundary;

/// A request the host wrote wrong: what is named `what` is not there.
fn missing(what: &str) -> Failure {
    Failure::new(Failure::REQUEST, format_args!("{what} is null"))
}

/// Holds `len` to a number of `T` memory can hold. A host that counts with a
/// sign hands a length of -1 over as the largest there is, and a slice of
/// more bytes than [`isize::MAX`] is undefined before any is read.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where they would be more bytes than that.
#[cfg(any(
    feature = "cloudevents",
    feature = "http",
    feature = "locale",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
    feature = "webauthn",
    feature = "webhook"
))]
fn counted<T>(len: usize) -> Result<(), Failure> {
    let bytes = len.checked_mul(size_of::<T>());
    if bytes.is_some_and(|bytes| isize::try_from(bytes).is_ok()) {
        Ok(())
    } else {
        Err(Failure::new(
            Failure::REQUEST,
            "a length is more than memory holds",
        ))
    }
}

/// The bytes `len` long at `ptr`, which the host lends for the call. Where
/// `len` is 0 they are none, wherever `ptr` points.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `ptr` is null and `len` is not 0,
/// or `len` is more bytes than memory holds.
///
/// # Safety
///
/// Where `len` is not 0 and `ptr` is not null, `ptr` points to `len` bytes
/// that are not written while the call reads them.
#[cfg(any(
    feature = "cloudevents",
    feature = "http",
    feature = "locale",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
    feature = "webauthn",
    feature = "webhook"
))]
pub(crate) unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> Result<&'a [u8], Failure> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err(missing("a pointer to bytes of a length above 0"));
    }
    counted::<u8>(len)?;
    // SAFETY: `ptr` is not null, and this function's caller vouches that it
    // points to `len` bytes no one writes while they are read; a byte has
    // no alignment to keep.
    Ok(unsafe { std::slice::from_raw_parts(ptr, len) })
}

/// The text `len` bytes long at `ptr`, which the host lends for the call.
///
/// # Errors
///
/// As [`bytes`], and a [`Failure`] of kind `request` where the bytes are
/// not UTF-8. It quotes nothing of them.
///
/// # Safety
///
/// As [`bytes`].
#[cfg(any(
    feature = "cloudevents",
    feature = "http",
    feature = "locale",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
    feature = "webauthn",
    feature = "webhook"
))]
pub(crate) unsafe fn text<'a>(ptr: *const u8, len: usize) -> Result<&'a str, Failure> {
    // SAFETY: this function's caller vouches for the bytes as `bytes` asks.
    let bytes = unsafe { bytes(ptr, len) }?;
    std::str::from_utf8(bytes).map_err(|_| Failure::new(Failure::REQUEST, "the text is not UTF-8"))
}

/// The text at `ptr`, or none where `ptr` is null.
///
/// # Errors
///
/// As [`text`].
///
/// # Safety
///
/// As [`bytes`].
#[cfg(feature = "secret")]
pub(crate) unsafe fn text_or_none<'a>(
    ptr: *const u8,
    len: usize,
) -> Result<Option<&'a str>, Failure> {
    if ptr.is_null() {
        return Ok(None);
    }
    // SAFETY: this function's caller vouches for the bytes as `bytes` asks.
    unsafe { text(ptr, len) }.map(Some)
}

/// The secrets of `lent`, handles the host lends for the call, in the order
/// a call's JSON names them by their places.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where its pointer is null and its length
/// is not 0 or more than memory holds, where a pointer of the list is not where a pointer may start,
/// or where a handle of the list is null or not where a handle may start,
/// which names its place, and one of kind [`FAULT`] where a call a handle
/// of the list was lent to broke off. A secret is only read, so a call that
/// breaks off with a list of them leaves each whole and none marked.
///
/// # Safety
///
/// Where the length is not 0 and the pointer is not null, it points to as
/// many handles, which are not written while the call reads them, each
/// null or one the library handed over and has not freed.
#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "openid",
    feature = "redact",
    feature = "session",
    feature = "token",
    feature = "webhook"
))]
pub(crate) unsafe fn secrets<'a>(lent: LunarlightSecrets) -> Result<Vec<&'a Secret>, Failure> {
    let LunarlightSecrets { ptr, len } = lent;
    if len == 0 {
        return Ok(Vec::new());
    }
    if ptr.is_null() {
        return Err(missing("a pointer to secrets of a length above 0"));
    }
    counted::<*const LunarlightSecret>(len)?;
    if !ptr.is_aligned() {
        return Err(Failure::new(
            Failure::REQUEST,
            "the secrets do not start where a pointer may",
        ));
    }
    // SAFETY: `ptr` is not null and is aligned, and this function's caller
    // vouches that it points to `len` handles no one writes while they are
    // read.
    let handles: &'a [*const LunarlightSecret] = unsafe { std::slice::from_raw_parts(ptr, len) };
    let held = handles.iter().enumerate().map(|(place, &handle)| {
        let unheld = || {
            Failure::new(
                Failure::REQUEST,
                format_args!("the secret at {place} is null or no handle"),
            )
        };
        if !handle.is_aligned() {
            return Err(unheld());
        }
        // SAFETY: the handle is aligned, and this function's caller vouches
        // that it is null or one the library handed over and has not
        // freed, which no one frees while the call reads it.
        let secret: &'a LunarlightSecret = unsafe { handle.as_ref() }.ok_or_else(unheld)?;
        secret.broken().unbroken()?;
        Ok(&secret.0)
    });
    held.collect()
}

/// The numbers `len` long at `ptr`, which the host lends for the call.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `ptr` is null and `len` is not 0,
/// where `len` is more numbers than memory holds, or where `ptr` is not
/// where a number of four bytes may start.
///
/// # Safety
///
/// Where `len` is not 0 and `ptr` is not null, `ptr` points to `len`
/// numbers that are not written while the call reads them.
#[cfg(feature = "redact")]
pub(crate) unsafe fn numbers<'a>(ptr: *const u32, len: usize) -> Result<&'a [u32], Failure> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err(missing("a pointer to numbers of a length above 0"));
    }
    counted::<u32>(len)?;
    if !ptr.is_aligned() {
        return Err(Failure::new(
            Failure::REQUEST,
            "the numbers do not start where a number of four bytes may",
        ));
    }
    // SAFETY: `ptr` is not null and is aligned, and this function's caller
    // vouches that it points to `len` numbers no one writes while they are
    // read.
    Ok(unsafe { std::slice::from_raw_parts(ptr, len) })
}

/// The handle `handle`, which the host lends for the call, or hands over
/// for it to take.
///
/// # Errors
///
/// A [`Failure`] of kind `request` that names `what`, where it is null, and
/// one of kind [`FAULT`] where a call it was lent to broke off.
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
pub(crate) fn held<H: Held>(handle: Option<H>, what: &str) -> Result<H::Lent, Failure> {
    handle.ok_or_else(|| missing(what))?.lent()
}

/// Whether a call a handle was lent to broke off in a panic, which it
/// carries for as long as it lives. Such a call may have left what the
/// handle holds half-written, a stream that lost its place among the bytes
/// of a secret it was holding back, so every later call it is lent to is a
/// [`FAULT`], and the host frees it.
#[derive(Default)]
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
pub(crate) struct Broken(AtomicBool);

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
impl Broken {
    /// Refuses a handle a call broke off with.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind [`FAULT`] where a call it was lent to broke off.
    pub(crate) fn unbroken(&self) -> Result<(), Failure> {
        if self.0.load(Ordering::Relaxed) {
            Err(broken())
        } else {
            Ok(())
        }
    }
}

/// The refusal of a handle a call broke off with, which no code of the
/// library makes on purpose.
#[cold]
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
fn broken() -> Failure {
    Failure::new(
        FAULT,
        "the handle was lent to a call that broke off, and is used no more",
    )
}

/// A type the library hands over as a handle, which carries a [`Broken`].
/// The host orders the calls it lends one to itself, so whether one broke
/// off is read and written with no order of its own.
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
pub(crate) trait Handle {
    /// Whether a call it was lent to broke off.
    fn broken(&self) -> &Broken;
}

/// Makes the tuple struct `$handle`, whose fields are what it holds and
/// its [`Broken`], a [`Handle`], made with `$handle::of`.
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
macro_rules! handle {
    ($handle:ident($held:ty)) => {
        impl $handle {
            /// `held`, as a handle no call has broken.
            pub(crate) fn of(held: $held) -> Self {
                Self(held, $crate::abi::Broken::default())
            }
        }

        impl $crate::abi::Handle for $handle {
            fn broken(&self) -> &$crate::abi::Broken {
                &self.1
            }
        }
    };
}
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
pub(crate) use handle;

/// A handle a call is lent, for as long as the call holds it: where the
/// call breaks off in a panic while it does, the handle is marked broken as
/// the panic unwinds through it, before [`called`] catches the panic.
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
pub(crate) struct Lent<R: Deref<Target: Handle>> {
    handle: R,
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
impl<R: Deref<Target: Handle>> Deref for Lent<R> {
    type Target = R::Target;

    fn deref(&self) -> &Self::Target {
        &self.handle
    }
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
impl<R: DerefMut<Target: Handle>> DerefMut for Lent<R> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.handle
    }
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
impl<R: Deref<Target: Handle>> Drop for Lent<R> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.handle.broken().0.store(true, Ordering::Relaxed);
        }
    }
}

/// What a call is lent a handle as: one it reads or changes as a [`Lent`],
/// and one it takes whole as itself, which goes with the call.
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
pub(crate) trait Held: Sized {
    /// The handle as the call holds it.
    type Lent;

    /// The handle, lent to the call.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind [`FAULT`] where a call it was lent to broke off.
    fn lent(self) -> Result<Self::Lent, Failure>;
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
impl<'a, H: Handle> Held for &'a H {
    type Lent = Lent<&'a H>;

    fn lent(self) -> Result<Self::Lent, Failure> {
        self.broken().unbroken()?;
        Ok(Lent { handle: self })
    }
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
impl<'a, H: Handle> Held for &'a mut H {
    type Lent = Lent<&'a mut H>;

    fn lent(self) -> Result<Self::Lent, Failure> {
        self.broken().unbroken()?;
        Ok(Lent { handle: self })
    }
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
impl<H: Handle> Held for Box<H> {
    type Lent = Self;

    fn lent(self) -> Result<Self::Lent, Failure> {
        self.broken().unbroken()?;
        Ok(self)
    }
}

/// Where an answer is written, which is written over without being read.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `out` is null.
pub(crate) fn place<T>(out: Option<&mut MaybeUninit<T>>) -> Result<&mut MaybeUninit<T>, Failure> {
    out.ok_or_else(|| missing("the pointer the answer is written to"))
}

/// Writes `value` where `out` points, which [`place`] found.
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
pub(crate) fn told<T>(out: &mut MaybeUninit<T>, value: T) -> LunarlightStatus {
    out.write(value);
    LunarlightStatus::Done
}

/// Hands `bytes` over where `out` points, which [`place`] found.
pub(crate) fn answered(
    out: &mut MaybeUninit<LunarlightBuffer>,
    bytes: impl Into<Vec<u8>>,
) -> LunarlightStatus {
    out.write(LunarlightBuffer::of(bytes.into()));
    LunarlightStatus::Done
}

/// Hands `bytes` over where `out` points, which [`place`] found, or the
/// buffer that holds nothing where there are none.
#[cfg(any(
    feature = "locale",
    feature = "openid",
    feature = "schedule",
    feature = "secret",
    feature = "statement"
))]
pub(crate) fn answered_or_none(
    out: &mut MaybeUninit<LunarlightBuffer>,
    bytes: Option<impl Into<Vec<u8>>>,
) -> LunarlightStatus {
    match bytes {
        Some(bytes) => answered(out, bytes),
        None => told(out, LunarlightBuffer::NONE),
    }
}

/// The refusal of the kind named by the text `kind` about what the JSON
/// `about` describes, as `engine` tells it, written into `refusal` as a
/// failure the host frees: the one shape of every `_refused` function, for
/// a host that makes a refusal itself.
///
/// # Safety
///
/// As [`text`] asks, of each of the two texts.
#[cfg(any(
    feature = "locale",
    feature = "openid",
    feature = "redact",
    feature = "webhook"
))]
pub(crate) unsafe fn refused(
    (kind, kind_len): (*const u8, usize),
    (about, about_len): (*const u8, usize),
    refusal: Option<&mut MaybeUninit<LunarlightFailure>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
    engine: impl FnOnce(&str, &str) -> Result<Failure, Failure>,
) -> LunarlightStatus {
    called(failure, || {
        let refusal = place(refusal)?;
        // SAFETY: this function's caller lends `kind_len` bytes at `kind`.
        let kind = unsafe { text(kind, kind_len) }?;
        // SAFETY: this function's caller lends `about_len` bytes at `about`.
        let about = unsafe { text(about, about_len) }?;
        let made = engine(kind, about)?;
        refusal.write(LunarlightFailure::of(&made));
        Ok(LunarlightStatus::Done)
    })
}

/// Hands `handle` over where `out` points, which [`place`] found, for the
/// host to free.
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
pub(crate) fn handed<H>(out: &mut MaybeUninit<Option<Box<H>>>, handle: H) -> LunarlightStatus {
    told(out, Some(Box::new(handle)))
}

/// A buffer of `len` bytes, each 0, for a host that cannot reach the
/// library's memory otherwise, as a host of the WebAssembly build cannot:
/// it writes its input there, lends it to a call, and frees it. A length
/// no buffer can be made of is the host's mistake, and refused.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_buffer_new(
    len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        let mut held = Vec::new();
        held.try_reserve_exact(len).map_err(|_| {
            Failure::new(Failure::REQUEST, "no buffer of that many bytes can be made")
        })?;
        held.resize(len, 0);
        Ok(answered(out, held))
    })
}

/// Frees the buffer of `len` bytes at `ptr` the library handed over,
/// writing 0 over each byte first: an answer may hold a secret, as what
/// `lunarlight_secret_expose` answers does. A null `ptr` is nothing to
/// free.
///
/// # Safety
///
/// `ptr` and `len` are a buffer the library handed over, which is not used
/// again, or `ptr` is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_buffer_free(ptr: *mut u8, len: usize) {
    if ptr.is_null() {
        return;
    }
    // SAFETY: the caller hands back a buffer `LunarlightBuffer::of` made of
    // a boxed slice of `len` bytes at `ptr`, and uses it no more, so it is
    // taken back as the box it was.
    let mut held = unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(ptr, len)) };
    held.zeroize();
}

/// Frees the message, the detail and what was said of `failure`, and
/// leaves it holding nothing. A null `failure` is nothing to free.
///
/// # Safety
///
/// `failure` is one the library wrote, whose buffers are not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_failure_free(failure: Option<&mut LunarlightFailure>) {
    let Some(failure) = failure else {
        return;
    };
    for buffer in [&mut failure.message, &mut failure.detail, &mut failure.said] {
        let LunarlightBuffer { ptr, len } = std::mem::replace(buffer, LunarlightBuffer::NONE);
        // SAFETY: the caller hands back a failure the library wrote, whose
        // buffers it handed over and which are used no more.
        unsafe { lunarlight_buffer_free(ptr, len) };
    }
    failure.kind = LunarlightStr::of("");
}

/// Holds `T` to `Send`: a handle is used from any thread, so each type the
/// library hands over as one is checked to be sent between threads where
/// it is built, and one that could not be fails the build.
#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
const fn sent<T: Send>() {}

#[cfg(feature = "cassette")]
const _: () = {
    sent::<crate::cassette::LunarlightCassette>();
    sent::<crate::cassette::LunarlightReplay>();
    sent::<crate::cassette::LunarlightRecorder>();
};
#[cfg(feature = "doctor")]
const _: () = sent::<crate::doctor::LunarlightReport>();
#[cfg(feature = "egress")]
const _: () = sent::<crate::egress::LunarlightEgress>();
#[cfg(feature = "locale")]
const _: () = {
    sent::<crate::locale::LunarlightTag>();
    sent::<crate::locale::LunarlightRange>();
    sent::<crate::locale::LunarlightAcceptLanguage>();
};
#[cfg(feature = "messageformat")]
const _: () = {
    sent::<crate::messageformat::LunarlightMessage>();
    sent::<crate::messageformat::LunarlightPluralRules>();
    sent::<crate::messageformat::LunarlightPluralForms>();
};
#[cfg(feature = "openid")]
const _: () = sent::<crate::openid::LunarlightIdToken>();
#[cfg(feature = "redact")]
const _: () = {
    sent::<crate::redact::LunarlightRedactor>();
    sent::<crate::redact::LunarlightStream>();
    sent::<crate::redact::LunarlightAlike>();
    sent::<crate::redact::learned::LunarlightGate>();
    sent::<crate::redact::learned::LunarlightLearned>();
    sent::<crate::redact::learned::LunarlightTold>();
};
#[cfg(feature = "schedule")]
const _: () = sent::<crate::schedule::LunarlightZone>();
#[cfg(feature = "secret")]
const _: () = sent::<crate::secret::LunarlightSecret>();
#[cfg(feature = "trace")]
const _: () = {
    sent::<crate::trace::LunarlightTraceEndpoint>();
    sent::<crate::trace::LunarlightTraceExport>();
    sent::<crate::trace::LunarlightTracer>();
    sent::<crate::trace::LunarlightSpan>();
    sent::<crate::trace::meter::LunarlightMeter>();
    sent::<crate::trace::meter::LunarlightCounter>();
    sent::<crate::trace::meter::LunarlightHistogram>();
    sent::<crate::trace::logger::LunarlightLogger>();
};
#[cfg(feature = "webhook")]
const _: () = sent::<crate::webhook::LunarlightVerified>();
#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
const _: () = sent::<crate::task::LunarlightTask>();

#[cfg(test)]
mod tests;
