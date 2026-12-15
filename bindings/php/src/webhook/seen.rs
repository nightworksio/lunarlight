//! `Lunarlight\Webhook\Seen`: where the deliveries that were accepted are
//! remembered, which an application implements.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::convert::FromZval;
use ext_php_rs::flags::DataType;
use ext_php_rs::types::{ZendObject, Zval};

use crate::interface;

/// The name of the interface an application's store implements.
const SEEN: &str = "Lunarlight\\Webhook\\Seen";

/// Registers `Seen`, where the deliveries that were accepted are
/// remembered: an interface, because only the application knows what its
/// processes share, as a replay is sent to whichever did not see the first.
///
/// `insert` remembers `id` up to and including `until`, and answers
/// whether it was new. Looking and remembering are one step, such as an
/// insert that a unique key refuses: with two, two copies that arrive
/// together are both new. A store that throws refuses the delivery.
/// `release` forgets `id`, one it does not hold included, so that a
/// delivery whose handling failed is new to its sender's next attempt.
///
/// # Errors
///
/// Where PHP refuses the interface, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let insert = FunctionBuilder::new_abstract("insert")
        .arg(Arg::new("id", DataType::String).sensitive())
        .arg(Arg::new("until", DataType::object("DateTimeImmutable")))
        .returns(DataType::Bool, false, false);
    let release = FunctionBuilder::new_abstract("release")
        .arg(Arg::new("id", DataType::String).sensitive())
        .returns(DataType::Void, false, false);
    interface::declare(SEEN, &[], vec![insert, release])
}

/// An application's store, as a method that accepts a delivery once is
/// handed one: an object that implements `Seen`.
#[derive(Clone, Copy)]
pub struct Seen<'a>(pub(crate) &'a ZendObject);

impl<'a> FromZval<'a> for Seen<'a> {
    const TYPE: DataType = DataType::object(SEEN);

    fn from_zval(value: &'a Zval) -> Option<Self> {
        let object = value.object()?;
        let seen = interface::declared(SEEN)?;
        object.instance_of(seen).then_some(Self(object))
    }
}
