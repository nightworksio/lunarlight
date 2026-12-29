//! `Lunarlight\Ci\Log`: what a job writes to its log without a runner
//! reading a command in it.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_json::Options;

use crate::json::Limits;
use crate::thrown::made_by_factories;

/// What a job writes to its log without a runner reading a command in it. Of
/// static methods alone.
#[php_class]
#[php(name = "Lunarlight\\Ci\\Log")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Log;

#[php_impl]
impl Log {
    /// The JSON `text` on one line of a log, in which no runner reads a
    /// command and whatever reads it as JSON reads what the text said, or
    /// nothing where it is no JSON within `limits`, `Lunarlight\Json\Limits`'
    /// own where they are left out.
    #[php(sensitive(text))]
    pub fn inert_json(text: &str, limits: Option<&Limits>) -> Option<String> {
        let options = Options::new().limits(Limits::or_own(limits));
        lunarlight_ci::inert_json_within(text, &options)
    }
}
