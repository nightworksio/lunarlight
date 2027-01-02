//! Functions a test calls, in a build with debug assertions alone, in which
//! PHP meets a fatal error: two call what they are handed, one in each kind
//! of handler, and one asks PHP for memory. Each holds something a fatal
//! error must not leave behind, and the last tells how much was dropped.

use std::cell::Cell;
use std::panic::AssertUnwindSafe;

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
use ext_php_rs::flags::DataType;
use ext_php_rs::types::{ZendCallable, ZendStr, Zval};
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
    let callable = callable.and_then(|callable| ZendCallable::new(callable).ok());
    let _ = callable.map(|callable| calling::call(&callable, vec![]));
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
