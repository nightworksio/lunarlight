//! A panic, told to PHP as a fault: an `Error` whose message is the
//! bridge's `Failure::FAULT_SAID`, which quotes nothing the panic said.
//!
//! No code of the extension or of an engine panics on purpose, and a panic
//! cannot cross into PHP. Its payload may quote a value it was handed, a
//! secret among them, so nothing of it is printed or thrown. Three places
//! keep it so:
//!
//! - the panic hook, which writes nothing of a panic of the extension's
//!   where Rust's own writes the payload to standard error, and marks the
//!   thread as one that panicked. Any other panic of the process it hands
//!   to the hook that was there before it, so that code beside the
//!   extension, a thread an engine started or another extension that
//!   shares Rust's library with it, is told of its panics as it would be
//!   without the extension;
//! - `caught`, around the body of every handler the extension writes
//!   itself, which a panic would otherwise abort the process from;
//! - PHP's hook on a thrown exception, which says again in the fixed words
//!   the `Error` ext-php-rs throws for a panic it caught in a handler it
//!   wrote, whose message quotes the payload: a method of a class, and a
//!   property or an object's handler.
//!
//! ext-php-rs tells a panic as an object is dropped as a warning that quotes
//! the payload, which no hook of PHP's can say again. No class of the
//! extension runs code of its own as it is dropped: what each holds drops
//! as plain data does, and zeroizing a secret's bytes cannot panic.

use std::cell::Cell;
use std::ffi::CStr;
use std::panic::{self, AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;

use ext_php_rs::convert::IntoZval;
use ext_php_rs::ffi::{
    ZEND_INTERNAL_FUNCTION, ext_php_rs_executor_globals, zend_read_property,
    zend_throw_exception_hook,
};
use ext_php_rs::types::{ZendObject, Zval};
use lunarlight_bridge::Failure;

use crate::property;

/// A hook PHP calls with an exception as it is thrown.
type Hook = unsafe extern "C" fn(*mut ZendObject);

thread_local! {
    /// Whether the thread panicked since the last exception it threw.
    static PANICKED: Cell<bool> = const { Cell::new(false) };
    /// How many runs of `unwound` the thread is in: the body of a handler
    /// the extension writes itself, or its start.
    static ENTERED: Cell<u32> = const { Cell::new(0) };
    /// Whether PHP started a request on the thread: its executor globals
    /// of the thread are there to read from then on, for as long as the
    /// thread lives.
    static REQUEST: Cell<bool> = const { Cell::new(false) };
}

/// The hook PHP called before the extension's, which the extension's calls
/// after its own work. It is never put back: PHP calls it only while it runs
/// code, which it no longer does once it shuts the extension down.
static BEFORE: OnceLock<Option<Hook>> = OnceLock::new();

/// What the message of the `Error` ext-php-rs throws for a panic it caught
/// starts with, before it quotes the payload.
const QUOTED: &str = "Rust panic";

/// The property an exception holds its message in.
const MESSAGE: &CStr = c"message";

/// The name the extension is loaded by, which PHP keeps with each function
/// it registered.
const MODULE: &CStr = c"lunarlight";

/// Sets the panic hook and PHP's hook on a thrown exception, as PHP starts
/// the extension, once and before any request.
///
/// The panic hook takes over the one there before, and keeps it for every
/// panic that is not the extension's.
pub(crate) fn startup() {
    let before = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        if ours() {
            // A thread that is ending holds no flag to set, and throws
            // nothing after.
            let _ = PANICKED.try_with(|panicked| panicked.set(true));
        } else {
            before(info);
        }
    }));
    // SAFETY: PHP starts an extension on one thread, before any request, so
    // nothing reads the hook while it is read here.
    let before = unsafe { zend_throw_exception_hook };
    let kept = BEFORE.set(before);
    if kept.is_ok() {
        // SAFETY: as above, nothing reads the hook while it is written; the
        // hook written is a function of the extension's, loaded for as long
        // as the process runs.
        unsafe { zend_throw_exception_hook = Some(thrown) };
    }
}

/// Marks the thread as one PHP runs requests on, as PHP starts one: the
/// panic hook may then read what PHP runs on it. Between two requests PHP
/// runs nothing on it, and its globals stay.
pub(crate) extern "C" fn request_started(_kind: i32, _module_number: i32) -> i32 {
    // A thread that is ending starts no request.
    let _ = REQUEST.try_with(|request| request.set(true));
    crate::version::SUCCESS
}

/// What `work` comes to, or nothing where it panicked, which is then told
/// by whoever asked. The thread stays marked as one that panicked until it
/// next throws: the fault `caught` throws, whose words the hook keeps.
///
/// While `work` runs, the thread is in the extension's own code, and the
/// panic hook writes nothing of a panic there.
pub(crate) fn unwound<T>(work: impl FnOnce() -> T) -> Option<T> {
    let _entered = Entered::new();
    catch_unwind(AssertUnwindSafe(work)).ok()
}

/// The thread in `unwound`, for as long as the value lives: it leaves as
/// the value drops, whether `work` answered or panicked.
struct Entered;

impl Entered {
    fn new() -> Self {
        let _ = ENTERED.try_with(|entered| entered.set(entered.get().saturating_add(1)));
        Self
    }
}

impl Drop for Entered {
    fn drop(&mut self) {
        let _ = ENTERED.try_with(|entered| entered.set(entered.get().saturating_sub(1)));
    }
}

/// Whether a panic on this thread is the extension's: one in `unwound`, or
/// one on a thread PHP runs requests on, but where PHP runs a function
/// another extension registered.
///
/// On such a thread, the extension's code runs only where PHP calls into
/// it: a function or a method it registered, a method ext-php-rs writes the
/// handler of among them, or a property or an object's handler, which run
/// within the code of whoever read them. A thread PHP runs no request on,
/// one an engine started among them, runs no code of the extension's that
/// PHP called. A panic within another extension's function is that
/// extension's, where it shares Rust's library with this one.
fn ours() -> bool {
    let entered = ENTERED.try_with(|entered| entered.get() > 0);
    let request = REQUEST.try_with(Cell::get);
    entered.unwrap_or(false) || (request.unwrap_or(false) && !running_theirs())
}

/// Whether PHP runs a function another extension registered, on a thread
/// PHP runs requests on.
fn running_theirs() -> bool {
    // SAFETY: PHP started a request on the thread, so its executor globals
    // of the thread are there, whose place ext-php-rs's own function finds
    // as PHP's code does.
    let globals = unsafe { ext_php_rs_executor_globals() };
    // SAFETY: the executor globals of the thread, which live while PHP runs
    // on it, or null; they are read, not written.
    let globals = unsafe { globals.as_ref() };
    // SAFETY: the frame PHP runs, which lives while PHP runs it, or null
    // where it runs none.
    let frame = globals.and_then(|globals| unsafe { globals.current_execute_data.as_ref() });
    // SAFETY: the function of a frame, which lives while the frame does,
    // or null.
    let function = frame.and_then(|frame| unsafe { frame.func.as_ref() });
    let Some(function) = function else {
        return false;
    };
    // SAFETY: every member of a function's union starts with its type, so
    // the type is read whichever member it is.
    let kind = unsafe { function.type_ };
    if u32::from(kind) != ZEND_INTERNAL_FUNCTION {
        return false;
    }
    // SAFETY: a function of that type is the union's `internal_function`,
    // whose module is the extension that registered it, which lives while
    // PHP runs, or null.
    let module = unsafe { function.internal_function.module.as_ref() };
    module.is_some_and(|module| {
        // SAFETY: a module's name, where it has one, is a string that ends
        // with a nul, which lives as long as the module does.
        module.name.is_null() || unsafe { CStr::from_ptr(module.name) } != MODULE
    })
}

#[cfg(any(
    debug_assertions,
    feature = "backoff",
    feature = "cbor",
    feature = "crawl",
    feature = "glob",
    feature = "ip",
    feature = "json",
    feature = "jsonld",
    feature = "locale",
    feature = "redact",
    feature = "units",
    feature = "webhook"
))]
/// Runs `work`, the body of a handler the extension writes itself, and
/// throws the fault where it panicked: an `Error` that says
/// `Failure::FAULT_SAID`.
pub(crate) fn caught(work: impl FnOnce()) {
    use ext_php_rs::exception::PhpException;

    if unwound(work).is_none() {
        let fault = Failure::FAULT_SAID.to_owned();
        PhpException::new(fault, 0, ext_php_rs::zend::ce::error()).throw();
    }
}

/// PHP's hook on a thrown exception: where the thread panicked since it
/// last threw, and what is thrown is the `Error` ext-php-rs made of the
/// panic, its message is the fault's. The hook before is called after.
unsafe extern "C" fn thrown(exception: *mut ZendObject) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let panicked = PANICKED.with(|panicked| panicked.replace(false));
        // SAFETY: PHP calls the hook with the object it throws, which lives
        // while it is thrown, or with null where it throws one again.
        let exception = unsafe { exception.as_mut() };
        if let Some(exception) = exception.filter(|_| panicked) {
            said(exception);
        }
    }));
    if let Some(before) = BEFORE.get().copied().flatten() {
        // SAFETY: the hook before is PHP's or another extension's, called
        // with what PHP called this one with, as PHP would have called it.
        unsafe { before(exception) };
    }
}

/// Writes the fault's message over that of `exception`, where it is the
/// `Error` ext-php-rs made of a panic.
fn said(exception: &mut ZendObject) {
    let scope = exception.ce;
    let mut read = Zval::new();
    // SAFETY: `exception` is a live object whose class declares `message`,
    // read as the code of its own class reads it, silently; `read` outlives
    // the call. PHP answers where the property is, or `read`.
    let message = unsafe {
        zend_read_property(
            scope,
            exception,
            MESSAGE.as_ptr(),
            MESSAGE.count_bytes(),
            true,
            &raw mut read,
        )
    };
    // SAFETY: what PHP answered is the property or `read`, each of which
    // lives while `exception` and `read` do, or null.
    let message = unsafe { message.as_ref() };
    let quoted = message
        .and_then(Zval::str)
        .is_some_and(|message| message.starts_with(QUOTED));
    if !quoted {
        return;
    }
    if let Ok(mut fixed) = Failure::FAULT_SAID.into_zval(false) {
        property::written(exception, scope, "message", &mut fixed);
    }
}

#[cfg(debug_assertions)]
pub(crate) use entries::tests;

#[cfg(debug_assertions)]
/// Functions a test calls, in a build with debug assertions alone. Two
/// panic with a credential: one in a handler of the extension's own, and
/// one where ext-php-rs catches it, as it does in a handler it writes. The
/// third starts a thread, as an engine may, that panics with a credential
/// in the extension's own code, which is said in no words, and then with
/// words of no secret outside it, which the hook before the extension's
/// tells of.
mod entries {
    use std::thread;

    use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
    use ext_php_rs::types::Zval;
    use ext_php_rs::zend::{ExecuteData, run_handler};

    use super::{caught, unwound};

    /// What each panics with, spelled in two halves so that no scanner
    /// reads it as a real credential.
    const SAID: &str = concat!("whsec_", "n0t-a-real-one-4u");

    /// What the thread the third starts panics with.
    const ELSEWHERE: &str = "a thread PHP runs no request on panicked";

    /// The functions, under `Lunarlight\Native\Tests\`.
    pub(crate) fn tests(module: ModuleBuilder) -> ModuleBuilder {
        module
            .function(FunctionBuilder::new(
                "Lunarlight\\Native\\Tests\\panicked",
                panicked,
            ))
            .function(FunctionBuilder::new(
                "Lunarlight\\Native\\Tests\\panickedWhereExtPhpRsCatches",
                panicked_where_ext_php_rs_catches,
            ))
            .function(FunctionBuilder::new(
                "Lunarlight\\Native\\Tests\\panickedOnAnotherThread",
                panicked_on_another_thread,
            ))
    }

    /// Panics in a handler of the extension's own.
    extern "C" fn panicked(_: &mut ExecuteData, _: &mut Zval) {
        caught(|| refused(SAID));
    }

    /// Panics where ext-php-rs catches it, as it does in a handler it
    /// writes.
    extern "C" fn panicked_where_ext_php_rs_catches(_: &mut ExecuteData, _: &mut Zval) {
        run_handler(|| refused(SAID));
    }

    /// Starts a thread that panics twice, and waits for it: the function
    /// answers, and the second panic, out of the extension's own code, is
    /// told by the hook before the extension's.
    extern "C" fn panicked_on_another_thread(_: &mut ExecuteData, _: &mut Zval) {
        caught(|| {
            // What the thread panicked with is told by the hook alone. Where
            // the system starts no thread nothing panics, and the test, which
            // reads what the hook told, fails.
            if let Ok(thread) = thread::Builder::new().spawn(panicking) {
                let _ = thread.join();
            }
        });
    }

    /// What the thread `panicked_on_another_thread` starts runs: a panic
    /// in the extension's own code, and then one out of it.
    fn panicking() {
        let _ = unwound(|| refused(SAID));
        refused(ELSEWHERE);
    }

    /// Panics with `said`, as an engine's check panics that quotes what it
    /// was handed: it holds for no text but the empty one, and each of these
    /// is handed one that is not.
    fn refused(said: &str) {
        assert!(said.is_empty(), "{said}");
    }
}
