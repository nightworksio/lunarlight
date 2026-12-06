//! The proof that a package answered through the extension, in a build with
//! the `guard` feature, which is for tests and never for a release.
//!
//! A package that delegates to the extension gives the same answers as one
//! that does not: that is the point of both. So the answers cannot show which
//! code gave them, and a package whose hand-off is broken passes every vector
//! with its own code. This build keeps count instead:
//!
//! - `Lunarlight\Native\Guard::calls()` answers how often each method of a
//!   class under `Lunarlight\` was called since PHP started, by
//!   `Class::method`. It counts the native classes and the packages' own
//!   alike, through the engine's observer, so no method can be left out of
//!   the count by being forgotten in it. A package's vectors in native mode
//!   fail a case that called no `Lunarlight\Native\…` method, or that called
//!   a method of the package's own engine.
//! - The setting `lunarlight.guard_version`, given as
//!   `-d lunarlight.guard_version=…`, stands in for the version of every
//!   component. A package's vectors run with another version than its own
//!   prove that it falls back to its own code: no native method is called,
//!   and every answer is still right.

use std::collections::BTreeMap;
use std::ffi::CStr;
use std::sync::Mutex;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::{ClassFlags, IniEntryPermission};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use ext_php_rs::zend::{
    ExecuteData, ExecutorGlobals, FcallInfo, FcallObserver, IniEntryDef, IniEntryDefs,
};

/// The setting that stands in for every component's version.
const SETTING: &CStr = c"lunarlight.guard_version";

/// The setting, empty unless it is given: an empty version is no version.
static SETTINGS: IniEntryDefs<2> = IniEntryDefs::new([
    IniEntryDef::new(SETTING, c"", IniEntryPermission::System),
    IniEntryDef::end(),
]);

/// How often each method was called, by `Class::method`.
static CALLS: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());

/// The namespace every counted class is in.
const COUNTED: &str = "Lunarlight\\";

/// The count, and the class that answers it.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module.fcall_observer(|| Counter).class::<Guard>()
}

/// Registers the setting, and answers the version it stands in with, if it
/// was given.
pub(crate) fn version(module_number: i32) -> Option<String> {
    IniEntryDef::register(SETTINGS.as_slice(), module_number);
    let name = SETTING.to_str().ok()?;
    ExecutorGlobals::get()
        .ini_values()
        .remove(name)
        .flatten()
        .filter(|version| !version.is_empty())
}

/// Counts each call of a method of a class under `Lunarlight\`.
struct Counter;

impl FcallObserver for Counter {
    fn should_observe(&self, info: &FcallInfo) -> bool {
        info.class_name
            .is_some_and(|class| class.starts_with(COUNTED))
    }

    fn begin(&self, execute_data: &ExecuteData) {
        let Some(called) = called(execute_data) else {
            return;
        };
        if let Ok(mut calls) = CALLS.lock() {
            *calls.entry(called).or_default() += 1;
        }
    }

    fn end(&self, _execute_data: &ExecuteData, _retval: Option<&Zval>) {}
}

/// The method `execute_data` runs, as `Class::method`.
fn called(execute_data: &ExecuteData) -> Option<String> {
    let function = execute_data.function()?;
    // SAFETY: every member of the engine's `zend_function` union begins with
    // the same `common` header, so it is the header whichever member the
    // engine wrote.
    let common = unsafe { &function.common };
    // SAFETY: `scope` is null or the class the method belongs to, which the
    // engine keeps for as long as the method can be called.
    let class = unsafe { common.scope.as_ref() }?;
    // SAFETY: `function_name` is null or a string the function owns, which
    // lives as long as the function does.
    let name = unsafe { common.function_name.as_ref() }?;
    let name = String::from_utf8_lossy(name.as_bytes());
    Some(format!("{}::{name}", class.name()?))
}

/// What the guard build counted.
#[php_class]
#[php(name = "Lunarlight\\Native\\Guard")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Guard;

#[php_impl]
impl Guard {
    /// How often each method of a class under `Lunarlight\` was called since
    /// PHP started, by `Class::method`, in the order of their names.
    ///
    /// # Errors
    ///
    /// None in practice: a count that cannot be put in an array.
    pub fn calls() -> PhpResult<ZBox<ZendHashTable>> {
        let mut answer = ZendHashTable::new();
        let calls = CALLS.lock().map(|calls| calls.clone()).unwrap_or_default();
        for (called, count) in calls {
            answer.insert(called, i64::try_from(count).unwrap_or(i64::MAX))?;
        }
        Ok(answer)
    }
}
