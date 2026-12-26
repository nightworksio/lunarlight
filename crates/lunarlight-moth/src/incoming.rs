//! A request as its route's handler is given it.

use std::fmt;
use std::sync::Arc;

use http::request::Parts;
use http::{Extensions, HeaderMap, Method, Uri, Version};
use lunarlight_http::PathTemplate;

use crate::ids::RequestId;
use crate::log::Logger;
use crate::pipeline::Limits;
use crate::refusal::Refusal;
use crate::wiring::Need;

/// A request a route or an application's fallback answers, as its
/// extractors read it: what the `http` crate holds of it, its whole body,
/// the values its path gives the route's parameters, its id, what it logs
/// through, and how much of it the application reads.
pub struct Incoming {
    parts: Parts,
    body: Vec<u8>,
    template: Option<Arc<PathTemplate>>,
    values: Vec<(String, String)>,
    logger: Logger,
    limits: Limits,
}

impl Incoming {
    /// The request of `parts` and `body`, which `template` matched with
    /// `values`, each as the path writes it, or no route's did, which logs
    /// through `logger`, and of which the application reads as much as
    /// `limits` say.
    pub(crate) const fn new(
        parts: Parts,
        body: Vec<u8>,
        template: Option<Arc<PathTemplate>>,
        values: Vec<(String, String)>,
        logger: Logger,
        limits: Limits,
    ) -> Self {
        Self {
            parts,
            body,
            template,
            values,
            logger,
            limits,
        }
    }

    /// How much of it the application reads: what an extractor that reads
    /// its body holds the body to.
    #[must_use]
    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// Its id, where the application gives requests one.
    #[must_use]
    pub const fn id(&self) -> Option<&RequestId> {
        self.logger.id()
    }

    /// What it logs through.
    #[must_use]
    pub const fn logger(&self) -> &Logger {
        &self.logger
    }

    /// Its method.
    #[must_use]
    pub const fn method(&self) -> &Method {
        &self.parts.method
    }

    /// Its target, as it was received.
    #[must_use]
    pub const fn uri(&self) -> &Uri {
        &self.parts.uri
    }

    /// The version of HTTP it came by.
    #[must_use]
    pub const fn version(&self) -> Version {
        self.parts.version
    }

    /// Its headers.
    #[must_use]
    pub const fn headers(&self) -> &HeaderMap {
        &self.parts.headers
    }

    /// What the host and the pipeline put beside it.
    #[must_use]
    pub const fn extensions(&self) -> &Extensions {
        &self.parts.extensions
    }

    /// What the `http` crate holds of it, whole: what a guard of a group
    /// is asked of.
    pub(crate) const fn parts(&self) -> &Parts {
        &self.parts
    }

    /// What the `http` crate holds of the request, for the middleware of
    /// a group to put more beside it.
    pub(crate) const fn parts_mut(&mut self) -> &mut Parts {
        &mut self.parts
    }

    /// What the host and the pipeline put beside it, to put more: what a
    /// webhook's check proved, the connection its route holds, and what an
    /// extractor of its handler made once for every request.
    pub(crate) const fn extensions_mut(&mut self) -> &mut Extensions {
        &mut self.parts.extensions
    }

    /// The `T` put beside it, for an extractor that takes what an
    /// admission, middleware or the way its route was added gives.
    ///
    /// # Errors
    ///
    /// [`Refusal::Unwired`] with the need `need` names, where nothing gave
    /// one: the need the extractor's [`Extract::wiring`](crate::Extract::wiring)
    /// says, which an application that started has met.
    pub fn given<T: Clone + Send + Sync + 'static>(
        &self,
        need: impl FnOnce() -> Need,
    ) -> Result<T, Refusal> {
        let found = self.extensions().get::<T>().cloned();
        found.ok_or_else(|| Refusal::Unwired { need: need() })
    }

    /// The request, with `value` put beside it, in place of any of its type:
    /// for a [`Handler`](crate::Handler) that does something before another
    /// and hands it what it read, which an extractor of the other's reads
    /// from [`extensions`](Self::extensions).
    #[must_use]
    pub fn beside<T: Clone + Send + Sync + 'static>(mut self, value: T) -> Self {
        self.parts.extensions.insert(value);
        self
    }

    /// Its whole body.
    #[must_use]
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// The template of the route that answers it; none where no route
    /// does, and the handler of [`App::fallback`](crate::App::fallback) is
    /// handed it.
    #[must_use]
    pub fn template(&self) -> Option<&PathTemplate> {
        self.template.as_deref()
    }

    /// The value its path gives the parameter `name`, as the path writes
    /// it, encoded; none where the template has no such parameter.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&str> {
        named(&self.values, name)
    }

    /// The value of each parameter, by its name, in the order the template
    /// names them.
    pub(crate) fn values(&self) -> impl Iterator<Item = (&str, &str)> {
        borrowed(&self.values)
    }
}

/// The first value of `name` among `pairs` of a name and a value.
pub(crate) fn named<'p>(pairs: &'p [(String, String)], name: &str) -> Option<&'p str> {
    pairs
        .iter()
        .find(|(named, _)| named == name)
        .map(|(_, value)| value.as_str())
}

/// Each of `pairs` of a name and a value, borrowed, in their order.
pub(crate) fn borrowed(pairs: &[(String, String)]) -> impl Iterator<Item = (&str, &str)> {
    pairs
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
}

/// Its method and its route's template alone: its target, its headers
/// and its body may carry a credential.
impl fmt::Debug for Incoming {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Incoming")
            .field("method", self.method())
            .field("template", &self.template().map(PathTemplate::as_str))
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
