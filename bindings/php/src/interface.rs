//! The interfaces an application implements and the extension calls, as
//! `Lunarlight\Webhook\Seen`, declared when PHP starts the extension.
//!
//! Each is built by hand rather than from a trait of `#[php_interface]`: its
//! methods take and give PHP's own classes, such as a `DateTimeImmutable`,
//! by name, and the extension calls them on what an application hands over,
//! so no type of Rust implements them.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use ext_php_rs::args::ArgInfoTables;
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::class::ClassEntryInfo;
use ext_php_rs::flags::{ClassFlags, MethodFlags};
use ext_php_rs::zend::ClassEntry;

/// Every interface the extension declared, by its name: the class PHP made
/// of it, which the extension tells an application's object by, and the
/// argument tables of its methods, which PHP reads for as long as the
/// extension is loaded. Each is kept until PHP starts the extension again.
static KEPT: Mutex<BTreeMap<String, Kept>> = Mutex::new(BTreeMap::new());

/// An interface as PHP registered it: the class, which a build with
/// `messageformat` or `webhook` reads, and the argument tables, which Rust
/// never reads. That field is held only so they live, which its leading
/// underscore says.
struct Kept {
    #[cfg(any(feature = "http", feature = "messageformat", feature = "webhook"))]
    entry: &'static ClassEntry,
    _tables: ArgInfoTables,
}

// SAFETY: the class and the tables are written only while PHP starts the
// extension, and dropped only when it starts it again, after it let go of
// the class they were registered with. Rust reads the class, and never the
// tables; PHP reads both, from any of its threads, as it reads every
// class's.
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

#[cfg(any(feature = "http", feature = "messageformat", feature = "webhook"))]
/// The interface `name`, as PHP registered it when the extension declared
/// it, or nothing where it declared none of that name.
pub(crate) fn declared(name: &str) -> Option<&'static ClassEntry> {
    let kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    kept.get(name).map(|kept| kept.entry)
}

/// Keeps `interface` and its argument tables for as long as PHP may read
/// them, in place of those of an earlier start.
fn keep(interface: &'static mut ClassEntry, tables: ArgInfoTables) {
    let name = interface.name().unwrap_or_default().to_owned();
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    kept.insert(
        name,
        Kept {
            #[cfg(any(feature = "http", feature = "messageformat", feature = "webhook"))]
            entry: interface,
            _tables: tables,
        },
    );
}
