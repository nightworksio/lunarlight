//! Functions a test calls, in a build with debug assertions alone.
//!
//! Each panics by purpose, so this file alone of the extension is one its
//! row in the architecture table lets stop the process.

use std::{iter, thread};

use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
use ext_php_rs::flags::DataType;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::{ExecuteData, run_handler};

use super::{PANICKED, caught, unwound};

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
        .function(
            FunctionBuilder::new(
                "Lunarlight\\Native\\Tests\\panickedAndWentOn",
                panicked_and_went_on,
            )
            .returns(DataType::Bool, false, false),
        )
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

/// Panics in the extension's own code, which goes on and throws nothing for
/// it. It answers whether the thread is marked as one that panicked, as it
/// stays until it next throws.
extern "C" fn panicked_and_went_on(_: &mut ExecuteData, answered: &mut Zval) {
    caught(|| {
        let _ = unwound(|| refused(SAID));
        answered.set_bool(PANICKED.get());
    });
}

/// What the thread `panicked_on_another_thread` starts runs: a panic
/// in the extension's own code, and then one out of it, which is not there
/// where the first was not.
fn panicking() {
    let _ = unwound(|| refused(SAID));
    refused(PANICKED.get().then_some(ELSEWHERE).unwrap_or_default());
}

/// Panics with `said`, as a check would that quotes what it was handed:
/// it holds for no text but the empty one, and each of these is handed
/// one that is not. The check runs within a closure, so the
/// function, which never returns, has no end of its own to reach.
fn refused(said: &str) {
    iter::once(said).for_each(|said| assert!(said.is_empty(), "{said}"));
}
