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
//!   extension, such as a thread an engine started, is told of its panics
//!   as it would be without the extension;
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
//!
//! A fatal error of PHP's is no panic and no exception: PHP says it, and
//! jumps out of every frame to the one that catches it, a bailout. Memory
//! past `memory_limit`, the time a script may take and a file that does not
//! compile each end a request so. It is met in two places:
//!
//! - in PHP's code, which the extension calls through `calling` alone. The
//!   call catches the jump, and `jumped` unwinds the extension's frames in
//!   its place, with no word to the panic hook, so that each drops and wipes
//!   what it holds. Where the handler ends the bailout goes on: in `caught`,
//!   or, in a handler ext-php-rs wrote, in PHP's hook on a thrown exception,
//!   as ext-php-rs throws the `Error` of a panic there. The application is
//!   thrown nothing, and its request ends as PHP ends it;
//! - in PHP's allocator, as an answer is made into PHP's values. That jump
//!   goes straight to the handler's end, and leaves the memory the frames
//!   between held to the process, unwiped. What must not outlive the
//!   request even then is held in a `BailoutGuard`, as `lent` holds it.
//!
//! A PHP that has `memory_hard_limit_percent` does not jump out of its
//! allocator. It hands over what was asked past `memory_limit`, so the
//! handler ends and drops what it holds, and ends the request at the next
//! instruction it runs. Past the hard limit, twice `memory_limit` and at
//! most 1 GiB above it unless it is set, it ends the process there, with the
//! exit code 137, and nothing is dropped: the system takes back all the
//! process held.
//!
//! A fiber of the application's that is suspended within a call of the
//! extension's as another meets a fatal error is never run to its end: PHP
//! marks every object as one it is done with, the fiber among them. What the
//! extension's frames in it hold then stays in the process, unwiped, and
//! nothing here is told of it. After an `exit` such a fiber is ended.
//!
//! PHP runs destructors after an `exit`, and so as the frames that unwind for
//! one let go of what they hold. A fatal error met in such a destructor is
//! caught by nothing here, and jumps past the frames that are left: what
//! those hold stays in the process too. After a fatal error PHP runs none.
//!
//! Such an end of the request, and an `exit`, come back from PHP's code as
//! an exception pending that is no `Throwable`, and so does the end of a
//! fiber that is let go of. `ended` unwinds the extension's frames for it
//! and leaves it pending, so that no code here takes it for what a callable
//! threw and lets the request go on.

use std::cell::Cell;
use std::ffi::CStr;
use std::panic::{self, AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::sync::OnceLock;

use ext_php_rs::convert::IntoZval;
#[cfg(any(debug_assertions, fault_caught))]
use ext_php_rs::exception::PhpException;
use ext_php_rs::ffi::{zend_read_property, zend_throw_exception_hook};
use ext_php_rs::types::{ZendObject, Zval};
#[cfg(any(debug_assertions, fault_caught))]
use ext_php_rs::zend::{CatchError, try_catch};
use ext_php_rs::zend::{ExecutorGlobals, bailout};
use lunarlight_bridge::Failure;

use crate::property;

/// A hook PHP calls with an exception as it is thrown.
type Hook = unsafe extern "C" fn(*mut ZendObject);

thread_local! {
    /// Whether the thread panicked since the last exception it threw.
    static PANICKED: Cell<bool> = const { Cell::new(false) };
    /// Whether the extension's frames unwind for a fatal error of PHP's,
    /// which goes on where they end.
    static JUMPED: Cell<bool> = const { Cell::new(false) };
    /// How many runs of `unwound` and `caught` the thread is in: the
    /// extension's start, or the body of a handler it writes itself.
    static ENTERED: Cell<u32> = const { Cell::new(0) };
    /// Whether PHP started a request on the thread, which it runs requests
    /// on from then on, for as long as the thread lives.
    static REQUEST: Cell<bool> = const { Cell::new(false) };
}

/// The hook PHP called before the extension's, which the extension's calls
/// after its own work, or [`unhooked`] where PHP had none. It is never put
/// back: PHP calls it only while it runs code, which it no longer does once
/// it shuts the extension down.
static BEFORE: OnceLock<Hook> = OnceLock::new();

/// What the message of the `Error` ext-php-rs throws for a panic it caught
/// starts with, before it quotes the payload.
const QUOTED: &str = "Rust panic";

/// The property an exception holds its message in.
const MESSAGE: &CStr = c"message";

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
    let kept = BEFORE.set(before.unwrap_or(unhooked));
    if kept.is_ok() {
        // SAFETY: as above, nothing reads the hook while it is written; the
        // hook written is a function of the extension's, loaded for as long
        // as the process runs.
        unsafe { zend_throw_exception_hook = Some(thrown) };
    }
}

/// Marks the thread as one PHP runs requests on, as PHP starts one: a
/// panic on it is the extension's from then on. Between two requests PHP
/// runs nothing on it. A fatal error of the request before is over, also
/// where PHP met another as it was handed the first.
pub(crate) extern "C" fn request_started(_kind: i32, _module_number: i32) -> i32 {
    // A thread that is ending starts no request.
    let _ = REQUEST.try_with(|request| request.set(true));
    let _ = JUMPED.try_with(|jumped| jumped.set(false));
    crate::module::SUCCESS
}

/// What `work` comes to, or nothing where it panicked, which is then told
/// by whoever asked. The thread stays marked as one that panicked until it
/// next throws.
///
/// While `work` runs, the thread is in the extension's own code, and the
/// panic hook writes nothing of a panic there.
pub(crate) fn unwound<T>(work: impl FnOnce() -> T) -> Option<T> {
    let _entered = Entered::new();
    catch_unwind(AssertUnwindSafe(work)).ok()
}

/// The thread in `unwound` or `caught`, for as long as the value lives: it leaves as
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

/// Whether a panic on this thread is the extension's: one in `unwound` or
/// `caught`, or any on a thread PHP runs requests on.
///
/// On such a thread, the extension's code runs only where PHP calls into
/// it: a function or a method it registered, a method ext-php-rs writes the
/// handler of among them, or a property or an object's handler, which run
/// within the code of whoever read them, another extension's function among
/// them. Whatever else runs there is PHP's code, which never reaches this
/// hook: an extension written in Rust carries a hook of its own, unless it
/// shares Rust's library with this one, which a build makes only where it
/// is asked to, and then its panics there go unwritten too, as a payload of
/// either may quote a secret. A thread PHP runs no request on, one an
/// engine started among them, runs no code of the extension's that PHP
/// called.
fn ours() -> bool {
    let entered = ENTERED.try_with(|entered| entered.get() > 0);
    let request = REQUEST.try_with(Cell::get);
    entered.unwrap_or(false) || request.unwrap_or(false)
}

#[cfg(any(debug_assertions, fault_caught))]
/// Runs `work`, the body of a handler the extension writes itself, and
/// throws the fault where it panicked: an `Error` that says
/// `Failure::FAULT_SAID`. A fatal error of PHP's met in it goes on from
/// here, once what `work` held is dropped.
pub(crate) fn caught(work: impl FnOnce()) {
    let ended = {
        let _entered = Entered::new();
        try_catch(AssertUnwindSafe(work))
    };
    told(&ended);
}

#[cfg(any(debug_assertions, fault_caught))]
/// Tells PHP how the work of `caught` ended: nothing where it answered, the
/// fault where it panicked, and a fatal error of PHP's goes on. It is one
/// function for every handler, apart from `caught`, which is built once for
/// each: coverage counts the lines of the one build that runs the most.
fn told(ended: &Result<(), CatchError>) {
    let goes_on = match ended {
        Ok(()) => return,
        Err(CatchError::Bailout) => true,
        Err(_) => JUMPED.replace(false),
    };
    if !goes_on {
        let fault = Failure::FAULT_SAID.to_owned();
        PhpException::new(fault, 0, ext_php_rs::zend::ce::error()).throw();
        return;
    }
    // SAFETY: PHP is in the handler it called, whose frames hold nothing
    // that is to be dropped: `work` is gone, and `ended` held no memory, as
    // what `jumped` unwinds with is an empty text. The jump goes to where
    // the engine catches the fatal error `work` met.
    unsafe { bailout() }
}

#[cfg(any(debug_assertions, calling))]
/// Goes on with a fatal error of PHP's that a call into PHP's code caught,
/// by unwinding the extension's frames, which drops what each holds.
/// `running` is the function PHP ran as it was called, the handler's own:
/// PHP forgot it as it jumped, and throws nothing where it runs none.
pub(crate) fn jumped(running: *mut ext_php_rs::zend::ExecuteData) -> ! {
    // What PHP was throwing as it met the error, as a function that threw
    // while the time ran out: the request ends with the error, and while
    // one is pending nothing else is thrown, which is how this goes on.
    ExecutorGlobals::clear_exception();
    ExecutorGlobals::get_mut().current_execute_data = running;
    JUMPED.set(true);
    // An empty text holds no memory, for the jump that follows to pass. The
    // panic hook is not called.
    panic::resume_unwind(Box::new(""))
}

#[cfg(any(debug_assertions, calling))]
/// Nothing, unless what a call into PHP's code left pending is the end of the
/// request or of the fiber: then it unwinds the extension's frames, which
/// drops what each holds. It stays pending, and nothing is thrown over it
/// where the handler ends.
pub(crate) fn ended() {
    let ends = ExecutorGlobals::get()
        .exception()
        .is_some_and(|pending| pending.is_unwind_exit() || pending.is_graceful_exit());
    if ends {
        // The panic hook is not called.
        panic::resume_unwind(Box::new(""));
    }
}

/// PHP's hook on a thrown exception: where the thread panicked since it
/// last threw, and what is thrown is the `Error` ext-php-rs made of the
/// panic, its message is the fault's. The hook before is called after.
///
/// Where the extension's frames unwound for a fatal error of PHP's, that
/// `Error` is what ext-php-rs made of it: nothing is thrown, and the fatal
/// error goes on.
unsafe extern "C" fn thrown(exception: *mut ZendObject) {
    let goes_on = catch_unwind(AssertUnwindSafe(|| {
        let panicked = PANICKED.with(|panicked| panicked.replace(false));
        // SAFETY: PHP calls the hook with the object it throws, which lives
        // while it is thrown, or with null where it throws one again.
        let exception = unsafe { exception.as_mut() };
        let told = panicked || JUMPED.get();
        let Some(exception) = exception.filter(|exception| told && of_a_panic(exception)) else {
            return false;
        };
        let jumped = JUMPED.replace(false);
        if !jumped {
            said(exception);
        }
        jumped
    }));
    if goes_on.unwrap_or(false) {
        // It is pending, and PHP runs no function it was told to run at the
        // request's end while one is.
        ExecutorGlobals::clear_exception();
        // SAFETY: PHP calls the hook from the handler's end, as ext-php-rs
        // throws what it caught, and neither it nor this frame holds
        // anything that is to be dropped. The jump goes to where the engine
        // catches the fatal error, and PHP reads the object no more.
        unsafe { bailout() };
    }
    if let Some(before) = BEFORE.get() {
        // SAFETY: the hook before is PHP's, another extension's or
        // `unhooked`, called with what PHP called this one with, as PHP
        // would have called it.
        unsafe { before(exception) };
    }
}

/// The hook before the extension's where PHP had none: there is nothing
/// more to do with what is thrown.
extern "C" fn unhooked(_: *mut ZendObject) {}

/// Whether `exception` is the `Error` ext-php-rs made of what it caught.
fn of_a_panic(exception: &ZendObject) -> bool {
    let mut read = Zval::new();
    // SAFETY: `exception` is a live object whose class declares `message`,
    // read as the code of its own class reads it, silently; `read` outlives
    // the call. PHP answers where the property is, or `read`.
    let message = unsafe {
        zend_read_property(
            exception.ce,
            ptr::from_ref(exception).cast_mut(),
            MESSAGE.as_ptr(),
            MESSAGE.count_bytes(),
            true,
            &raw mut read,
        )
    };
    // SAFETY: what PHP answered is the property or `read`, each of which
    // lives while `exception` and `read` do, or null.
    let message = unsafe { message.as_ref() };
    message
        .and_then(Zval::str)
        .is_some_and(|message| message.starts_with(QUOTED))
}

/// Writes the fault's message over that of `exception`.
fn said(exception: &mut ZendObject) {
    let scope = exception.ce;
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
/// tells of. The last panics in the extension's own code, and goes on.
mod entries;

#[cfg(debug_assertions)]
/// Functions a test calls, in a build with debug assertions alone, in which
/// PHP meets a fatal error.
pub(crate) mod fatal;
