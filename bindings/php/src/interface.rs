//! The interfaces an application implements and the extension calls, as
//! `Lunarlight\Webhook\Seen`, declared when PHP starts the extension.
//!
//! Each is built by hand rather than from a trait of `#[php_interface]`: its
//! methods take and give PHP's own classes, such as a `DateTimeImmutable`,
//! by name, and the extension calls them on what an application hands over,
//! so no type of Rust implements them.

use std::sync::{Mutex, PoisonError};

use ext_php_rs::args::ArgInfoTables;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::class::ClassEntryInfo;
use ext_php_rs::flags::{ClassFlags, MethodFlags};
use ext_php_rs::zend::ClassEntry;

/// The argument tables of every interface's methods, which PHP reads for as
/// long as the extension is loaded, kept here by the interface's name until
/// PHP starts it again.
static KEPT: Mutex<Vec<(String, Kept)>> = Mutex::new(Vec::new());

/// Argument tables PHP reads through the pointers it was given, and Rust
/// never reads: the field is held only so the tables live, which its
/// leading underscore says.
struct Kept {
    _tables: ArgInfoTables,
}

// SAFETY: the tables are written only while PHP starts the extension, and
// dropped only when it starts it again, after it let go of the class they
// were registered with. Rust never reads them; PHP reads them, from any of
// its threads, as it reads every class's.
unsafe impl Send for Kept {}

/// Declares the interface `name`, which extends `extends` and has
/// `methods`, each public and abstract.
///
/// # Errors
///
/// Where PHP refuses the interface, which it does only for a name in use.
pub(crate) fn declare(
    name: &str,
    extends: &[ClassEntryInfo],
    methods: Vec<FunctionBuilder<'static>>,
) -> ext_php_rs::error::Result<()> {
    let mut interface = ClassBuilder::new(name).flags(ClassFlags::Interface);
    for parent in extends {
        interface = interface.implements(*parent);
    }
    for method in methods {
        interface = interface.method(method, MethodFlags::Public.union(MethodFlags::Abstract));
    }
    interface.registration(keep).register()
}

/// Keeps the argument tables of `interface` for as long as PHP may read
/// them, in place of those of an earlier start.
fn keep(interface: &'static mut ClassEntry, tables: ArgInfoTables) {
    let name = interface.name().unwrap_or_default().to_owned();
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    kept.retain(|(kept, _)| *kept != name);
    kept.push((name, Kept { _tables: tables }));
}
