//! `Lunarlight\Redact\Sighting`: a secret a scan found in a text, by its
//! rule and its place.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::number;
use crate::thrown::made_by_factories;

/// A secret found in a text: the rule that found it and where it starts, as
/// the crate answers them. It holds nothing of the secret, so it is shown
/// wherever the secret cannot be. Only a `Redactor` makes one.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Sighting")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Sighting {
    rule: String,
    offset: i64,
    line: i64,
}

impl Sighting {
    /// What the crate's `sighting` says.
    pub(super) fn of(sighting: &lunarlight_redact::Sighting) -> Self {
        let place = sighting.place();
        Self {
            rule: sighting.rule().to_owned(),
            offset: number::whole(place.offset()),
            line: number::whole(place.line()),
        }
    }
}

#[php_impl]
impl Sighting {
    /// The rule that found it, as a `Report` names it.
    #[php(getter)]
    pub fn get_rule(&self) -> String {
        self.rule.clone()
    }

    /// The byte of the text it starts at.
    #[php(getter)]
    pub fn get_offset(&self) -> i64 {
        self.offset
    }

    /// The line that is on, from 1, as an editor counts lines.
    #[php(getter)]
    pub fn get_line(&self) -> i64 {
        self.line
    }
}
