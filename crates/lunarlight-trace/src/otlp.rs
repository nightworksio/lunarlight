//! What every OTLP export is written of: the resource that made what it
//! carries, and the scope, the library, that wrote it down.
//!
//! An export is one resource and one scope, as a service is one process and
//! writes through one library, and what it carries in their order.

use std::sync::Arc;

use crate::attribute::{Scrub, Value, scrubbed_all};
use crate::limits::Limits;

pub mod json;
pub mod proto;

/// The key of the attribute that names the service, which OTLP asks every
/// resource for.
pub const SERVICE: &str = "service.name";

/// The name of the scope a tracer, a meter and a logger write under unless
/// they are given another: this crate's.
pub const SCOPE: &str = "lunarlight-trace";

/// What a tracing, a metering and a logging are each told of the service
/// before they start, written once: its name, the redactor every text
/// passes through, what it says of itself, the scope its records are
/// written under and how much is kept.
pub(crate) struct Described {
    pub(crate) service: String,
    pub(crate) scrub: Arc<dyn Scrub>,
    told: Vec<(String, Value)>,
    pub(crate) scope: Scope,
    pub(crate) limits: Limits,
}

impl Described {
    /// The service `service`, its texts through `scrub`, under this
    /// crate's [`Scope`] and within [`Limits::new`].
    pub(crate) fn new(service: &str, scrub: Arc<dyn Scrub>) -> Self {
        Self {
            service: service.to_owned(),
            scrub,
            told: Vec::new(),
            scope: Scope::default(),
            limits: Limits::new(),
        }
    }

    /// The service says `key` of `value` of itself.
    pub(crate) fn told(&mut self, key: &str, value: Value) {
        self.told.push((key.to_owned(), value));
    }

    /// The resource it is written as, each value through its redactor.
    pub(crate) fn resource(&mut self) -> Resource {
        let told = std::mem::take(&mut self.told);
        Resource::of(&self.scrub, self.limits, &self.service, told)
    }
}

/// The service that made what an export carries: its name, and what else
/// it says of itself, such as its version and where it runs, each through
/// a redactor.
#[derive(Debug, Clone, PartialEq)]
pub struct Resource {
    attributes: Vec<crate::Attribute>,
}

impl Resource {
    /// The service `service`, saying each of `told` of itself beside its
    /// name, each value passed through `scrub` as an attribute is and kept
    /// to as much as `limits` say.
    #[must_use]
    pub fn of(
        scrub: &(impl Scrub + ?Sized),
        limits: Limits,
        service: &str,
        told: impl IntoIterator<Item = (String, Value)>,
    ) -> Self {
        let named = (SERVICE.to_owned(), Value::from(service));
        let (attributes, _) = scrubbed_all(
            scrub,
            [named].into_iter().chain(told),
            limits.most_attributes(),
            limits.most_value(),
        );
        Self { attributes }
    }

    /// What it says of itself, its name first.
    #[must_use]
    pub fn attributes(&self) -> &[crate::Attribute] {
        &self.attributes
    }
}

/// The library that wrote down what an export carries: its name, and its
/// version where it says one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    name: String,
    version: Option<String>,
}

impl Scope {
    /// The library `name`, of no version said.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            version: None,
        }
    }

    /// The same, of the version `version`.
    #[must_use]
    pub fn version(mut self, version: &str) -> Self {
        self.version = Some(version.to_owned());
        self
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its version, where it says one.
    #[must_use]
    pub fn version_said(&self) -> Option<&str> {
        self.version.as_deref()
    }
}

/// This crate's scope, [`SCOPE`], of no version said, so that what an
/// export carries is written the same by every release.
impl Default for Scope {
    fn default() -> Self {
        Self::new(SCOPE)
    }
}
