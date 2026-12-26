//! What a feature crate adds to an application, as a typed part of it,
//! and which of it the application's host is to run.

use std::any::{Any, TypeId};

use crate::app::App;
use crate::held::Hold;

/// What a feature crate adds to an application: the consumers of its
/// queues, its workflows, the contract of its routes.
///
/// The core names no feature crate, so a part is a type of the crate that
/// adds it, which says here that it is one. An application keeps one of
/// each, put there and read by an extension trait of that crate, such as
/// `lunarlight-moth-queue`'s `AppQueues`: so an application is handed a
/// part by the call that names it, and never any value of any type.
///
/// A part is read as a host or a command sets up. No handler reads one: it
/// takes what it needs from the context or its request.
///
/// ```
/// use lunarlight_moth::{App, Feature, Hold};
///
/// /// The pages an application lists for a search engine.
/// #[derive(Default)]
/// struct Listed(Vec<&'static str>);
///
/// impl Feature for Listed {
///     fn work(&self) -> Option<&'static str> {
///         None
///     }
/// }
///
/// /// What an application gains with this part.
/// trait AppListed {
///     fn list(self, page: &'static str) -> Self;
/// }
///
/// impl<C: Send + Sync + 'static, K: Hold> AppListed for App<C, K> {
///     fn list(mut self, page: &'static str) -> Self {
///         let mut listed = self.take_feature::<Listed>().unwrap_or_default();
///         listed.0.push(page);
///         self.keep(listed)
///     }
/// }
///
/// let app = App::new(()).list("/about").list("/notes");
/// let listed = app.feature::<Listed>().ok_or("the application lists pages")?;
/// assert_eq!(listed.0, ["/about", "/notes"]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait Feature: Send + Sync + 'static {
    /// What of it the application's host is to run, in a word or two for
    /// whoever reads that a host does not, "the consumers of its queues";
    /// none where nothing is left for a host to do, as for a contract that
    /// is only read.
    fn work(&self) -> Option<&'static str>;
}

/// A part an application keeps, its type forgotten but for its identity.
struct Kept {
    kind: TypeId,
    part: Box<dyn Any + Send + Sync>,
}

/// The parts an application keeps, one of each type, in the order they
/// were last put there.
#[derive(Default)]
pub(crate) struct Features(Vec<Kept>);

impl Features {
    /// Keeps `part`, in place of any of its type kept before.
    fn put<F: Feature>(&mut self, part: F) {
        let kind = TypeId::of::<F>();
        self.0.retain(|kept| kept.kind != kind);
        self.0.push(Kept {
            kind,
            part: Box::new(part),
        });
    }

    /// The part of type `F`, where one is kept.
    fn get<F: Feature>(&self) -> Option<&F> {
        self.0.iter().find_map(|kept| kept.part.downcast_ref::<F>())
    }

    /// The part of type `F`, taken out, where one is kept.
    fn take<F: Feature>(&mut self) -> Option<F> {
        let kind = TypeId::of::<F>();
        let at = self.0.iter().position(|kept| kept.kind == kind)?;
        let part = self.0.remove(at).part.downcast::<F>().ok()?;
        Some(*part)
    }
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, with `part` a part of it, in place of one of its
    /// type: what the extension trait of a feature crate calls, as
    /// [`Feature`] says.
    #[must_use]
    pub fn keep<F: Feature>(mut self, part: F) -> Self {
        self.features.put(part);
        self
    }

    /// Its part `F`, where it has one.
    #[must_use]
    pub fn feature<F: Feature>(&self) -> Option<&F> {
        self.features.get()
    }

    /// Its part `F`, taken out of it, where it has one: for the extension
    /// trait that adds to the part, and for a host that owns what it runs.
    pub fn take_feature<F: Feature>(&mut self) -> Option<F> {
        self.features.take()
    }
}

#[cfg(test)]
mod tests;
