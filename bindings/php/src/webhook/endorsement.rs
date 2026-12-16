//! The keys of the Bot Framework's set endorsed for one channel, and those
//! it publishes for other channels alone, by their ids: what tells a key the
//! set does not publish from one it does not endorse for the channel.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use serde::Deserialize;

/// The keys of the Bot Framework's set endorsed for one channel, by their
/// ids, and the ids of those it publishes that are not.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\Endorsement")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Endorsement {
    endorsed: Vec<Option<String>>,
    passed_over: Vec<String>,
}

/// What the bridge names of an endorsement.
#[derive(Deserialize)]
pub(super) struct Named {
    endorsed: Vec<Option<String>>,
    passed_over: Vec<String>,
}

#[php_impl]
impl Endorsement {
    /// The id of each key endorsed for the channel that was read, in the
    /// order the set lists them, null for one that names none.
    #[php(getter)]
    pub fn get_endorsed(&self) -> Vec<Option<String>> {
        self.endorsed.clone()
    }

    /// The id of each key the set publishes that is not endorsed for the
    /// channel, once each, in the order the set lists them, and none a key
    /// endorsed for it names too.
    #[php(getter)]
    pub fn get_passed_over(&self) -> Vec<String> {
        self.passed_over.clone()
    }

    /// Whether `id` names a key the set publishes for other channels
    /// alone: a token that names one is no sign to fetch the set again.
    pub fn passes_over(&self, id: &str) -> bool {
        self.passed_over.iter().any(|over| over == id)
    }
}

impl From<Named> for Endorsement {
    fn from(named: Named) -> Self {
        Self {
            endorsed: named.endorsed,
            passed_over: named.passed_over,
        }
    }
}
