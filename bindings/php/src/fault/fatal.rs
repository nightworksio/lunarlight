//! Functions a test calls, in a build with debug assertions alone, in which
//! PHP meets a fatal error: two call what they are handed, one in each kind
//! of handler, one calls it with what nothing else holds, one meets the error
//! itself, and one asks PHP for memory. Each holds
//! something a fatal error must not leave behind, and the last tells how
//! much was dropped.

use std::cell::Cell;
use std::panic::AssertUnwindSafe;
use std::ptr;

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
use ext_php_rs::convert::IntoZval;
use ext_php_rs::error::Result;
use ext_php_rs::ffi::php_error_docref;
use ext_php_rs::flags::{DataType, ErrorType};
use ext_php_rs::types::{ZendStr, Zval};
use ext_php_rs::zend::{BailoutGuard, ExecuteData, run_handler};

use super::caught;
use crate::calling;

/// The bytes `past_memory` asks PHP for at once: past the 8 MiB a test
/// allows it, and within twice that, where PHP would end the process.
const PAST: usize = 8 << 20;

thread_local! {
    /// How many [`Held`] were dropped on the thread.
    static DROPPED: Cell<i64> = const { Cell::new(0) };
}

/// What a handler holds as it runs, as another holds a secret: it counts
/// that it was dropped.
struct Held;

impl Drop for Held {
    fn drop(&mut self) {
        DROPPED.set(DROPPED.get().saturating_add(1));
    }
}

/// The functions, under `Lunarlight\Native\Tests\`.
pub(crate) fn tests(module: ModuleBuilder) -> ModuleBuilder {
    module
        .function(
            FunctionBuilder::new("Lunarlight\\Native\\Tests\\called", called)
                .arg(Arg::new("callable", DataType::Callable)),
        )
        .function(
            FunctionBuilder::new(
                "Lunarlight\\Native\\Tests\\calledWhereExtPhpRsCatches",
                called_where_ext_php_rs_catches,
            )
            .arg(Arg::new("callable", DataType::Callable)),
        )
        .function(
            FunctionBuilder::new("Lunarlight\\Native\\Tests\\handedOver", handed_over)
                .arg(Arg::new("callable", DataType::Callable))
                .arg(Arg::new("made", DataType::Callable)),
        )
        .function(FunctionBuilder::new(
            "Lunarlight\\Native\\Tests\\erred",
            erred,
        ))
        .function(FunctionBuilder::new(
            "Lunarlight\\Native\\Tests\\pastMemory",
            past_memory,
        ))
        .function(
            FunctionBuilder::new("Lunarlight\\Native\\Tests\\dropped", dropped).returns(
                DataType::Long,
                false,
                false,
            ),
        )
}

/// Calls `$callable` in a handler of the extension's own, which holds
/// something meanwhile.
extern "C" fn called(call: &mut ExecuteData, _: &mut Zval) {
    caught(|| holding(call));
}

/// Calls `$callable` in a handler as ext-php-rs writes one, which holds
/// something meanwhile.
extern "C" fn called_where_ext_php_rs_catches(call: &mut ExecuteData, _: &mut Zval) {
    run_handler(AssertUnwindSafe(|| holding(call)));
}

/// Calls the argument of `call`, and holds something until it answered.
/// What it throws is thrown.
fn holding(call: &mut ExecuteData) {
    let _held = Held;
    let mut callable = Arg::new("callable", DataType::Callable);
    let parsed = call.parser().arg(&mut callable).parse().is_ok();
    let callable = callable.zval().filter(|_| parsed);
    let callable = callable.and_then(|callable| calling::callable(callable).ok());
    let _ = callable.map(|callable| calling::call(&callable, &[]));
}

/// A value that is handed to PHP itself, and no copy of it, so that the call
/// is the last to hold it.
#[derive(Clone, Copy)]
struct Given<'a>(&'a Cell<Zval>);

impl IntoZval for Given<'_> {
    const TYPE: DataType = DataType::Mixed;
    const NULLABLE: bool = true;

    fn set_zval(self, value: &mut Zval, _: bool) -> Result<()> {
        *value = self.0.take();
        Ok(())
    }
}

/// Calls `$callable` with what `$made` answers, which the call is the last
/// to hold, in a handler of the extension's own. The handler holds something
/// meanwhile, and something more once the call is over.
extern "C" fn handed_over(call: &mut ExecuteData, _: &mut Zval) {
    caught(|| {
        let _held = Held;
        let mut callable = Arg::new("callable", DataType::Callable);
        let mut made = Arg::new("made", DataType::Callable);
        let parser = call.parser().arg(&mut callable).arg(&mut made);
        let parsed = parser.parse().is_ok();
        let made = made.zval().filter(|_| parsed);
        let made = made.and_then(|made| calling::callable(made).ok());
        let made = made.and_then(|made| calling::call(&made, &[]).ok());
        let given = Cell::new(made.unwrap_or_default());
        let callable = callable.zval().filter(|_| parsed);
        let callable = callable.and_then(|callable| calling::callable(callable).ok());
        let _ = callable.map(|callable| calling::call(&callable, &[&Given(&given)]));
        let _after = Held;
    });
}

/// Has PHP meet a fatal error in a handler of the extension's own, outside
/// any call into PHP's code, which jumps past what the handler holds: a guard
/// drops it.
extern "C" fn erred(_: &mut ExecuteData, _: &mut Zval) {
    caught(|| {
        let _held = BailoutGuard::new(Held);
        let (kind, said) = (ErrorType::Error.bits().cast_signed(), c"met in a handler");
        // SAFETY: both texts are PHP's to read, null for none and one that
        // ends in a zero and lives as long as the process, and the second
        // holds no `%` that asks for another argument. PHP jumps from here,
        // past a frame that holds nothing but the guard.
        unsafe { php_error_docref(ptr::null(), kind, said.as_ptr()) };
    });
}

/// Asks PHP for more memory at once than a test allows it, in a handler
/// of the extension's own. Where PHP's allocator jumps past what the handler
/// holds, a guard drops it; where it hands the memory over and ends the
/// request after, the handler does.
extern "C" fn past_memory(_: &mut ExecuteData, _: &mut Zval) {
    caught(|| {
        let held = BailoutGuard::new((Held, vec![0_u8; PAST]));
        drop(ZendStr::new(held.1.as_slice(), false));
    });
}

/// How many of what the functions held was dropped.
extern "C" fn dropped(_: &mut ExecuteData, answered: &mut Zval) {
    caught(|| answered.set_long(DROPPED.get()));
}
