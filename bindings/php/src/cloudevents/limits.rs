//! `Lunarlight\CloudEvents\Limits`: how much of what somebody else sent is
//! read.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::number::{limit, whole};

/// How much is read: the bytes of a document, or of a message with its
/// attributes, how deep its JSON nests, the extensions of one event, and
/// the events of a batch.
#[php_class]
#[php(name = "Lunarlight\\CloudEvents\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(lunarlight_cloudevents::Limits);

#[php_impl]
impl Limits {
    /// The crate's own limits: 1 MiB, 128 deep, 64 extensions and 1000
    /// events.
    pub fn __construct() -> Self {
        Self(lunarlight_cloudevents::Limits::new())
    }

    /// The same limits, reading at most `bytes` bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.bytes(limit(bytes)?)))
    }

    /// The same limits, reading JSON nested at most `depth` deep.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn depth(&self, depth: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.depth(limit(depth)?)))
    }

    /// The same limits, taking at most `extensions` extensions of an event.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn extensions(&self, extensions: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.extensions(limit(extensions)?)))
    }

    /// The same limits, reading at most `events` events of a batch.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn events(&self, events: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.events(limit(events)?)))
    }

    /// The most bytes read.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// How deep the JSON read may nest.
    pub fn most_depth(&self) -> i64 {
        whole(self.0.most_depth())
    }

    /// The most extensions one event has.
    pub fn most_extensions(&self) -> i64 {
        whole(self.0.most_extensions())
    }

    /// The most events a batch holds.
    pub fn most_events(&self) -> i64 {
        whole(self.0.most_events())
    }
}

impl Limits {
    /// The limits `given`, or the crate's own.
    pub(super) fn or_own(given: Option<&Self>) -> lunarlight_cloudevents::Limits {
        given.map_or_else(lunarlight_cloudevents::Limits::new, |limits| limits.0)
    }
}
