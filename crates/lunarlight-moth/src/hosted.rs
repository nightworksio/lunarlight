//! What a feature crate adds to an application, as a typed part of it,
//! and which of it the application's host is to run.

use std::any::{Any, TypeId};

use lunarlight_http::PathTemplate;

use crate::app::App;
use crate::held::Hold;
use crate::start::StartError;

/// What the scheduled jobs of an application are called where its host fires
/// none.
#[cfg(feature = "schedule")]
const JOBS: &str = "its scheduled jobs";

/// What the work an application does once it has answered is called where its
/// host does none.
const AFTERWARDS: &str = "the work it does once it has answered";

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

    /// Adds to `_routes` each route it describes without the refusal a stranger
    /// may be answered there, as a caller writes it, `GET /notes/{id}`:
    /// `_admitted` says whether [`App::admitting_first`] holds a route of a
    /// template. It is asked as the application starts, where every route and
    /// every part is known in whatever order they were added. A part that
    /// describes no route adds none.
    fn unnamed(&self, _admitted: &dyn Fn(&PathTemplate) -> bool, _routes: &mut Vec<String>) {}
}

/// What a kept part adds by [`Feature::unnamed`], its type forgotten.
type Unnamed = fn(&(dyn Any + Send + Sync), &dyn Fn(&PathTemplate) -> bool, &mut Vec<String>);

/// Adds what `part`, an `F`, does to `routes`.
fn unnamed<F: Feature>(
    part: &(dyn Any + Send + Sync),
    admitted: &dyn Fn(&PathTemplate) -> bool,
    routes: &mut Vec<String>,
) {
    if let Some(part) = part.downcast_ref::<F>() {
        part.unnamed(admitted, routes);
    }
}

/// What a host runs of an application beside its requests, which it says as
/// it starts one with [`App::start`].
///
/// An application that keeps work its host leaves undone, a consumer no
/// message would reach or a workflow no instance of which would run, is
/// refused [`StartError::Unrun`]: found out later, it would be by what piled
/// up.
///
/// ```
/// use lunarlight_moth::Runs;
///
/// // A host with a timer, and no queue and no workflows of its own.
/// let runs = Runs::nothing().jobs().afterwards();
/// # drop(runs);
/// ```
#[derive(Debug, Clone)]
#[must_use]
pub struct Runs {
    everything: bool,
    packs: bool,
    streams: bool,
    kinds: Vec<TypeId>,
}

/// The scheduled jobs of an application, which are the core's own and so no
/// [`Feature`], among what a host runs.
enum Jobs {}

/// The work an application does once it has answered, which is the core's
/// own as well.
enum Afterwards {}

impl Runs {
    /// A host that answers requests, and runs nothing beside them.
    pub const fn nothing() -> Self {
        Self {
            everything: false,
            packs: false,
            streams: false,
            kinds: Vec::new(),
        }
    }

    /// Whatever an application keeps: for what starts one and serves none
    /// of its work, as a command that does one thing or a test, which calls
    /// what it means to run itself. A source of random bytes, which the host
    /// that serves the application gives it, is not asked of one either.
    pub const fn everything() -> Self {
        Self {
            everything: true,
            packs: false,
            streams: true,
            kinds: Vec::new(),
        }
    }

    /// The same, firing the application's scheduled jobs.
    pub fn jobs(mut self) -> Self {
        self.kinds.push(TypeId::of::<Jobs>());
        self
    }

    /// The same, doing the work the application does once it has answered:
    /// a host that asks for it through
    /// [`App::afterwards`](crate::App::afterwards) wherever it answered or
    /// ran a job. One that cannot work once an answer is sent leaves this
    /// out, and an application that keeps a mail or a span for then is
    /// refused as it starts.
    pub fn afterwards(mut self) -> Self {
        self.kinds.push(TypeId::of::<Afterwards>());
        self
    }

    /// The same, on a platform that packs an answer on its way to the
    /// client itself, by the client's `Accept-Encoding`, so that the
    /// application packs none: its
    /// [`Stage::Compression`](crate::Stage::Compression) is out.
    pub const fn packs(mut self) -> Self {
        self.packs = true;
        self
    }

    /// Whether its platform packs the answers.
    pub(crate) const fn is_packing(&self) -> bool {
        self.packs
    }

    /// The same, handing the application a request's body as it arrives,
    /// through [`App::answer_pieces`](crate::App::answer_pieces), and sending
    /// an answer as it is written, by
    /// [`Connection::Body`](crate::Connection::Body). A host that is handed a
    /// request whole, or sends an answer whole, leaves this out, and an
    /// application with a route that takes a
    /// [`BodyStream`](crate::BodyStream) or an
    /// [`AnswerStream`](crate::AnswerStream) is refused as it starts.
    pub const fn streams(mut self) -> Self {
        self.streams = true;
        self
    }

    /// Whether it streams bodies, or starts an application it does not serve.
    pub(crate) const fn is_streaming(&self) -> bool {
        self.streams
    }

    /// The same, running the part `F` of the application.
    pub fn feature<F: Feature>(mut self) -> Self {
        self.kinds.push(TypeId::of::<F>());
        self
    }

    /// Whether it is no host, and starts an application it does not serve.
    pub(crate) const fn is_everything(&self) -> bool {
        self.everything
    }

    /// Whether it runs what `kind` is the type of.
    fn has(&self, kind: TypeId) -> bool {
        self.everything || self.kinds.contains(&kind)
    }
}

/// A part an application keeps, its type forgotten but for its identity,
/// and what of it is its host's to run.
struct Kept {
    kind: TypeId,
    work: Option<&'static str>,
    unnamed: Unnamed,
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
            work: part.work(),
            unnamed: unnamed::<F>,
            part: Box::new(part),
        });
    }

    /// The type of each part kept, which meets a need [`Need::kept`] names.
    ///
    /// [`Need::kept`]: crate::Need::kept
    pub(crate) fn kinds(&self) -> impl Iterator<Item = TypeId> + '_ {
        self.0.iter().map(|kept| kept.kind)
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

    /// Whether a host that runs `runs` leaves none of its work undone.
    ///
    /// # Errors
    ///
    /// [`StartError::Unrun`], with everything it would leave.
    pub(crate) fn run_by(&self, runs: &Runs) -> Result<(), StartError> {
        #[cfg(feature = "schedule")]
        let jobs = self.has_jobs().then_some(JOBS);
        #[cfg(not(feature = "schedule"))]
        let jobs: Option<&'static str> = None;
        let jobs = jobs.filter(|_| !runs.has(TypeId::of::<Jobs>()));
        let left = self.has_afters() && !runs.has(TypeId::of::<Afterwards>());
        let after = left.then_some(AFTERWARDS);
        let parts = self.features.0.iter();
        let parts = parts.filter(|kept| !runs.has(kept.kind));
        let work: Vec<&'static str> = parts
            .filter_map(|kept| kept.work)
            .chain(jobs)
            .chain(after)
            .collect();
        if work.is_empty() {
            Ok(())
        } else {
            Err(StartError::Unrun { work })
        }
    }

    /// Whether each route a part of it describes names the refusal of what
    /// the application takes before it looks for one.
    ///
    /// # Errors
    ///
    /// [`StartError::Unnamed`], with every route that does not.
    pub(crate) fn told(&self) -> Result<(), StartError> {
        let admitted = |template: &PathTemplate| self.admits_first(template);
        let mut routes = Vec::new();
        for kept in &self.features.0 {
            (kept.unnamed)(&*kept.part, &admitted, &mut routes);
        }
        if routes.is_empty() {
            Ok(())
        } else {
            Err(StartError::Unnamed { routes })
        }
    }
}

#[cfg(test)]
mod tests;
