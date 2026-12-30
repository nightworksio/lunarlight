//! What an application finds of each request before its route answers it:
//! who sent it, as a feature crate checks a credential, put beside the
//! request for its handler's extractors to read.
//!
//! An extractor reads what a request holds and does not wait, so whatever
//! has to wait for a store or a verifier is done before the handler runs,
//! by an admission the application takes with [`App::admitting`]. The
//! core names no feature crate and checks no credential: a bearer token or
//! a session is `lunarlight-moth-auth`'s admission, and an application may
//! write its own.

use std::any::TypeId;

use http::Extensions;
use http::request::Parts;

use crate::app::App;
use crate::before::kinds;
use crate::carried::Carried;
use crate::held::Hold;

lunarlight_port::port! {
    /// What an application finds of each request its route or its fallback
    /// answers and reads it of, once its guards let the request past and
    /// before the handler runs, put beside it in its extensions: who sent it,
    /// as a bearer token or a session says.
    ///
    /// The core names no feature crate, so an application hands each
    /// admission it takes to [`App::admitting`], and every host runs it
    /// alike, as every host hands each request to [`App::answer`].
    ///
    /// An admission refuses nothing itself: it puts beside the request
    /// what it found, a credential that held or why it did not, and the
    /// extractor of its crate refuses, in the handler's place, a request
    /// that does not carry what it needs. So a route anyone may reach
    /// answers whatever a request carries, and one that needs who sent it
    /// is refused where nothing admitted them.
    ///
    /// It is asked of a request only where something that request reaches
    /// says that it reads what the admission finds, by its [`Wiring`]: an
    /// extractor of its handler's, middleware, a group. So a request to a
    /// route that takes no session costs the store of the sessions nothing,
    /// and one to a route that takes no access token has nobody ask the
    /// token's issuer, whatever the request carries. An admission that reads
    /// what another found is named beside that one.
    pub trait Admission: Sync {
        /// `request`, with what was found of it put beside it, in its
        /// extensions, for its handler's extractors to read.
        fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send => admit_boxed;
    }

    /// [`Admission`] as a trait object: every `Admission` is one, which is
    /// how an application keeps the admissions of the feature crates it is
    /// handed.
    pub trait DynAdmission;
}

/// Says that an admission found who sent `request`, and that it lets them
/// in: what an [`Admission`] calls where a credential held, as
/// `lunarlight-moth-auth`'s of a bearer token and of a session do.
///
/// The answer is then theirs alone: it is `Cache-Control: private,
/// no-store` (RFC 9111), so no cache keeps it and none gives it to
/// another, unless the handler writes a `Cache-Control` of its own, which
/// names who may keep it. A page anyone may see that greets whoever signed
/// in is theirs too. A page that many read takes nothing an admission finds,
/// or its handler says how it is kept.
///
/// ```
/// use std::task::Poll;
///
/// use http::request::Parts;
/// use lunarlight_moth::{Admission, App, Group, Need, Wiring, mark_admitted};
///
/// /// Admits whoever shows the pass of the office.
/// struct Office;
///
/// impl Admission for Office {
///     fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
///         if request.headers.contains_key("x-office") {
///             mark_admitted(request);
///         }
///         std::future::ready(())
///     }
/// }
///
/// let pass = Wiring::of(Need::admission::<Office>("a pass", "`Office`"));
/// let app = App::new(())
///     .admitting(Office)
///     .group(Group::new("").wired(pass), |app| app.get("/", || async { "rota" }))?;
/// let kept = |request: http::Request<Vec<u8>>| match lunarlight_port::poll_once(app.answer(request)) {
///     Poll::Ready(answer) => answer.headers().get("cache-control").cloned(),
///     Poll::Pending => None,
/// };
/// let inside = http::Request::get("/").header("x-office", "1").body(Vec::new())?;
/// assert_eq!(kept(inside).ok_or("nothing said")?, "private, no-store");
/// assert_eq!(kept(http::Request::get("/").body(Vec::new())?), None);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn mark_admitted(request: &Parts) {
    if let Some(carried) = Carried::of(request) {
        carried.admitted();
    }
}

/// Beside a request that not every admission of its application ran for: the
/// types of those that did not, as nothing it reaches says that it reads what
/// they find.
#[derive(Clone)]
pub(crate) struct Unasked {
    kinds: Vec<TypeId>,
    /// Whether that is each there is.
    #[cfg(feature = "limit")]
    every: bool,
}

impl Unasked {
    /// Whether the admission of `kind` did not run for the request of
    /// `extensions`, though its application took it.
    pub(crate) fn of(extensions: &Extensions, kind: TypeId) -> bool {
        let unasked = extensions.get::<Self>();
        unasked.is_some_and(|unasked| unasked.kinds.contains(&kind))
    }

    /// Whether none ran for the request of `extensions`, though its
    /// application took some.
    #[cfg(feature = "limit")]
    pub(crate) fn every(extensions: &Extensions) -> bool {
        extensions
            .get::<Self>()
            .is_some_and(|unasked| unasked.every)
    }
}

/// The admissions an application took, one of each type, in the order it
/// first took each.
#[derive(Default)]
pub(crate) struct Admissions {
    taken: Vec<(TypeId, Box<dyn DynAdmission + Send>)>,
    /// The types whose values beside a request are read of every one, by
    /// middleware of the application's.
    always: Vec<TypeId>,
}

impl Admissions {
    /// The same, with `admission` in place of one of its type, or after
    /// the others where it holds none.
    fn put<A: Admission + Send + 'static>(&mut self, admission: A) {
        let kind = TypeId::of::<A>();
        let admission: Box<dyn DynAdmission + Send> = Box::new(admission);
        match self.taken.iter_mut().find(|(held, _)| *held == kind) {
            Some((_, held)) => *held = admission,
            None => self.taken.push((kind, admission)),
        }
    }

    /// The type of each.
    pub(crate) fn kinds(&self) -> impl Iterator<Item = TypeId> {
        kinds(&self.taken)
    }

    /// Has those of `asks` run for every request.
    pub(crate) fn always(&mut self, asks: Vec<TypeId>) {
        self.always.extend(asks);
    }

    /// `request`, with what each admission found of it put beside it, each
    /// in turn, where one of `asks` or every request names it, and it is none
    /// of `ran`, which ran for the request already; and which of them did not
    /// run, as [`Unasked`], where any did not.
    pub(crate) async fn admit(&self, asks: &[&[TypeId]], ran: &[TypeId], request: &mut Parts) {
        let asked = |kind: &TypeId| {
            self.always.contains(kind) || asks.iter().any(|asks| asks.contains(kind))
        };
        self.run(asked, ran, request).await;
    }

    /// The same, before the route of `request` is looked for: those that
    /// `asks` names alone.
    pub(crate) async fn admit_first(&self, asks: &[TypeId], request: &mut Parts) {
        self.run(|kind: &TypeId| asks.contains(kind), &[], request)
            .await;
    }

    /// Runs each that `asked` says to and that is none of `ran`, in turn, and
    /// puts beside `request` which ran neither now nor before.
    async fn run(
        &self,
        asked: impl Fn(&TypeId) -> bool + Send,
        ran: &[TypeId],
        request: &mut Parts,
    ) {
        let mut kinds = Vec::new();
        for (kind, admission) in &self.taken {
            if ran.contains(kind) {
                continue;
            }
            if asked(kind) {
                admission.admit_boxed(request).await;
            } else {
                kinds.push(*kind);
            }
        }
        request.extensions.remove::<Unasked>();
        if !kinds.is_empty() {
            request.extensions.insert(Unasked {
                #[cfg(feature = "limit")]
                every: kinds.len() == self.taken.len(),
                kinds,
            });
        }
    }
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, putting what `admission` finds of a request beside
    /// it before its route's handler runs, after what the admissions it took
    /// before found, and in place of any admission of the same type: who
    /// sent it, as a bearer token or a session says, which
    /// `lunarlight-moth-auth` admits.
    ///
    /// A request is admitted only where what it reaches reads what the
    /// admission finds, as [`Admission`] says.
    ///
    /// The answer to whoever was admitted is theirs alone, and no cache
    /// keeps it, unless the handler says otherwise, as [`mark_admitted`]
    /// has it.
    ///
    /// A request is admitted once the guards of [`App::listening`], the
    /// body limit, a browser's preflight and the rate limits have let it
    /// past, and once a route is found for it or [`App::fallback`] is to
    /// answer it, so a request refused before then, or answered `404` or
    /// `405`, costs no store and no verifier anything. An application that
    /// would have a stranger told nothing of its paths admits first, with
    /// [`App::admitting_first`].
    #[must_use]
    pub fn admitting(mut self, admission: impl Admission + Send + 'static) -> Self {
        self.admissions.put(admission);
        self
    }

    /// Whether it admits requests through an admission of the type `A`
    /// already: for a feature crate that refuses a second one, which
    /// [`admitting`](Self::admitting) would put in place of the first.
    #[must_use]
    pub fn admits<A: Admission + 'static>(&self) -> bool {
        let kind = TypeId::of::<A>();
        self.admissions.kinds().any(|held| held == kind)
    }
}

#[cfg(test)]
mod tests;
