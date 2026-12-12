//! `Lunarlight\Webhook\Seen`: where the deliveries that were accepted are
//! remembered, which an application implements.

use std::sync::{Mutex, PoisonError};

use ext_php_rs::args::{Arg, ArgInfoTables};
use ext_php_rs::builders::{ClassBuilder, FunctionBuilder};
use ext_php_rs::convert::FromZval;
use ext_php_rs::flags::{ClassFlags, DataType, MethodFlags};
use ext_php_rs::types::{ZendObject, Zval};
use ext_php_rs::zend::ClassEntry;

/// The name of the interface an application's store implements.
const SEEN: &str = "Lunarlight\\Webhook\\Seen";

/// The argument tables of `Seen::insert`, which PHP reads for as long as
/// the extension is loaded, kept here until PHP starts it again.
static SEEN_ARGUMENTS: Mutex<Option<Kept>> = Mutex::new(None);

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

/// Registers `Seen`, where the deliveries that were accepted are
/// remembered: an interface, because only the application knows what its
/// processes share, as a replay is sent to whichever did not see the first.
///
/// Its one method remembers `id` up to and including `until`, and answers
/// whether it was new. Looking and remembering are one step, such as an
/// insert that a unique key refuses: with two, two copies that arrive
/// together are both new. A store that throws refuses the delivery.
///
/// # Errors
///
/// Where PHP refuses the interface, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    ClassBuilder::new(SEEN)
        .flags(ClassFlags::Interface)
        .method(
            FunctionBuilder::new_abstract("insert")
                .arg(Arg::new("id", DataType::String).sensitive())
                .arg(Arg::new("until", DataType::object("DateTimeImmutable")))
                .returns(DataType::Bool, false, false),
            MethodFlags::Public.union(MethodFlags::Abstract),
        )
        .registration(|_, arguments| {
            *SEEN_ARGUMENTS
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(Kept { _tables: arguments });
        })
        .register()
}

/// An application's store, as a method that accepts a delivery once is
/// handed one: an object that implements `Seen`.
#[derive(Clone, Copy)]
pub struct Seen<'a>(pub(crate) &'a ZendObject);

impl<'a> FromZval<'a> for Seen<'a> {
    const TYPE: DataType = DataType::object(SEEN);

    fn from_zval(value: &'a Zval) -> Option<Self> {
        let object = value.object()?;
        let seen = ClassEntry::try_find(SEEN)?;
        object.instance_of(seen).then_some(Self(object))
    }
}
