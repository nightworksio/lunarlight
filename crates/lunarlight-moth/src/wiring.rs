//! What a handler's extractors are wired to: what each needs an
//! application or a route to give it, known as the route is added, so
//! that an application that gives it to none is refused as it starts.

use std::any::TypeId;
use std::fmt;
use std::sync::Arc;

use http::{Extensions, Method};
use lunarlight_http::PathTemplate;

use crate::admission::{Admission, Unasked};
use crate::app::{App, Erased};
use crate::before::Before;
use crate::cors::add;
use crate::held::Hold;
use crate::hosted::Runs;
use crate::incoming::Incoming;
use crate::later::Leave;
use crate::nonce::Source;
use crate::reader::Readers;
use crate::start::StartError;
use crate::stream::read::BodyStream;
use crate::stream::write::AnswerStream;

/// The one thing an extractor takes that something else has to give it,
/// and what gives it.
///
/// An extractor names it in its [`Wiring`], and an application one of
/// whose routes needs what nothing gives does not start, as
/// [`StartError::Unwired`](crate::StartError::Unwired) says.
///
/// What gives it is named by its type, and not by a word: the admission or
/// the middleware the application is handed is the one the extractor asked
/// for or it is not, and no two are taken for each other. The words beside
/// it are for whoever reads the refusal: what is taken, and what gives it.
#[derive(Clone, PartialEq, Eq)]
pub struct Need(Asked);

/// What a [`Need`] is met by.
#[derive(Clone, PartialEq, Eq)]
enum Asked {
    /// A parameter of the route's path, which its template names.
    Parameter(&'static str),
    /// A type that puts something beside the request: an admission,
    /// middleware, or the way its route was added.
    Given {
        kind: TypeId,
        what: &'static str,
        by: &'static str,
    },
    /// The body of a request, or the answer to it, whole: met by every route
    /// that takes neither piece by piece.
    Whole {
        way: Way,
        what: &'static str,
        /// What is taken in its place beside a body read piece by piece,
        /// where something is.
        instead: Option<&'static str>,
    },
    /// Nothing: what is taken cannot be made, whatever the application is
    /// handed.
    Fault(String),
}

/// Which body something reads whole.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// A request's.
    Body,
    /// An answer's, which what keeps one to give again reads whole.
    #[cfg(feature = "idempotency")]
    Answer,
}

impl Way {
    /// The type that stands for it read or written piece by piece, and what
    /// that is called.
    fn streamed(self) -> (TypeId, &'static str) {
        match self {
            Self::Body => (TypeId::of::<BodyStream>(), "its body piece by piece"),
            #[cfg(feature = "idempotency")]
            Self::Answer => (
                TypeId::of::<AnswerStream>(),
                "an answer written piece by piece",
            ),
        }
    }
}

impl Need {
    /// The value of the path's parameter `name`, which the template of the
    /// route is to name, a group's prefix among it.
    #[must_use]
    pub const fn parameter(name: &'static str) -> Self {
        Self(Asked::Parameter(name))
    }

    /// `what`, which the admission `A` finds of each request, and which
    /// `by` hands the application: "a session", which
    /// "`AppAuth::sessions`" gives.
    #[must_use]
    pub fn admission<A: Admission + 'static>(what: &'static str, by: &'static str) -> Self {
        Self::given::<A>(what, by)
    }

    /// `what`, which the middleware `B` puts beside each request, handed
    /// to the application with [`App::before`](crate::App::before) or to a
    /// group the route is in with [`Group::before`](crate::Group::before),
    /// and which `by` names.
    ///
    /// Middleware is known by its type, so what an extractor needs is a
    /// type the application wrote: what [`before_fn`](crate::before_fn)
    /// makes of a function has none that can be named.
    #[must_use]
    pub fn middleware<B: Before + 'static>(what: &'static str, by: &'static str) -> Self {
        Self::given::<B>(what, by)
    }

    /// `what`, which the readers `R` find of each request, handed to the
    /// application with [`App::readers`](crate::App::readers), and which `by`
    /// names.
    #[must_use]
    pub fn reader<R: Readers + 'static>(what: &'static str, by: &'static str) -> Self {
        Self::given::<R>(what, by)
    }

    /// Something that cannot be made whatever the application is handed,
    /// as `fault` says, a noun and why: a body whose type has no schema,
    /// say. An application one of whose routes takes it never starts.
    #[must_use]
    pub fn fault(fault: impl Into<String>) -> Self {
        Self(Asked::Fault(fault.into()))
    }

    /// `what`, which the application has where it keeps a part of the type
    /// `F`, as [`App::keep`](crate::App::keep) keeps one, and which `by`
    /// names: what a feature crate's extractor needs of the part its
    /// extension trait keeps, and finds elsewhere, in the context say.
    ///
    /// The part is the application's, and nothing is put beside a request
    /// for it: a route that takes what it stands for costs the others
    /// nothing.
    #[must_use]
    pub fn kept<F: crate::Feature>(what: &'static str, by: &'static str) -> Self {
        Self::given::<F>(what, by)
    }

    /// `what`, which the type `T` stands for and the way its route was added,
    /// which `by` names, puts beside each request: what a feature crate's own
    /// route gives, as it says with [`Wiring::giving`].
    #[must_use]
    pub fn given<T: 'static>(what: &'static str, by: &'static str) -> Self {
        Self(Asked::Given {
            kind: TypeId::of::<T>(),
            what,
            by,
        })
    }

    /// Whether the application has the admission that gives this, and did not
    /// run it for the request whose `extensions` these are, as nothing the
    /// request reaches names it: false where it ran, whatever it found, and
    /// where the application has none.
    ///
    /// An extractor that reads what [`Wiring::where_given`] says, and does
    /// without it, asks this before it takes nothing found for nobody there.
    /// Another that hands it the request and forgets its wiring would else
    /// have it let in whoever it should hold.
    ///
    /// ```
    /// use std::sync::Arc;
    /// use std::task::Poll;
    ///
    /// use http::StatusCode;
    /// use http::request::Parts;
    /// use lunarlight_moth::{Admission, App, Extract, Incoming, Need, Wiring};
    ///
    /// /// Finds who is barred, which this one says of everybody.
    /// struct Bars;
    ///
    /// #[derive(Clone)]
    /// struct Barred;
    ///
    /// impl Admission for Bars {
    ///     fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
    ///         request.extensions.insert(Barred);
    ///         std::future::ready(())
    ///     }
    /// }
    ///
    /// /// That whoever sent the request is not barred.
    /// struct Welcome;
    ///
    /// impl Welcome {
    ///     fn need() -> Need {
    ///         Need::admission::<Bars>("who is barred", "`Bars`")
    ///     }
    /// }
    ///
    /// impl<C> Extract<C> for Welcome {
    ///     type Refused = StatusCode;
    ///
    ///     fn wiring() -> Wiring {
    ///         Wiring::where_given(Self::need())
    ///     }
    ///
    ///     fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
    ///         let extensions = incoming.extensions();
    ///         if Self::need().is_unasked(extensions) || extensions.get::<Barred>().is_some() {
    ///             return Err(StatusCode::FORBIDDEN);
    ///         }
    ///         Ok(Self)
    ///     }
    /// }
    ///
    /// /// Hands the request to `Welcome`, and does not say so.
    /// struct Hasty;
    ///
    /// impl<C> Extract<C> for Hasty {
    ///     type Refused = StatusCode;
    ///
    ///     fn wiring() -> Wiring {
    ///         Wiring::nothing()
    ///     }
    ///
    ///     fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, StatusCode> {
    ///         Welcome::extract(incoming, context).map(|_| Self)
    ///     }
    /// }
    ///
    /// let app = App::new(()).admitting(Bars).get("/", |_: Hasty| async { "in" })?;
    /// let request = http::Request::get("/").body(Vec::new())?;
    /// let Poll::Ready(answer) = lunarlight_port::poll_once(app.answer(request)) else {
    ///     return Err("the handler answers at once".into());
    /// };
    /// assert_eq!(answer.status(), StatusCode::FORBIDDEN);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn is_unasked(&self, extensions: &Extensions) -> bool {
        self.giver()
            .is_some_and(|kind| Unasked::of(extensions, kind))
    }

    /// The type whose value beside a request meets it, where one does.
    const fn giver(&self) -> Option<TypeId> {
        match self.0 {
            Asked::Given { kind, .. } => Some(kind),
            Asked::Parameter(_) | Asked::Whole { .. } | Asked::Fault(_) => None,
        }
    }

    /// Whether what the type `kind` puts beside a request meets it.
    pub(crate) fn is_given_by(&self, kind: TypeId) -> bool {
        self.giver() == Some(kind)
    }

    /// Whether `template` names the parameter it is.
    fn is_named_by(&self, template: &PathTemplate) -> bool {
        matches!(&self.0, Asked::Parameter(name) if template.parameters().any(|named| named == *name))
    }
}

impl fmt::Display for Need {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Asked::Parameter(name) => {
                write!(f, "the path's `{name}`, which its template does not name")
            }
            Asked::Given { what, by, .. } => write!(f, "{what}, which {by} gives"),
            Asked::Whole { what, .. } => write!(f, "{what}, which is read whole"),
            Asked::Fault(fault) => f.write_str(fault),
        }
    }
}

/// Its sentence: the identity of a type says nothing to whoever reads it.
impl fmt::Debug for Need {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Need").field(&self.to_string()).finish()
    }
}

/// What puts a value an extractor made once beside a request.
pub(crate) type Put = Box<dyn Fn(&mut Extensions) + Send + Sync>;

/// What an extractor is wired to: each [`Need`] something else meets, and
/// what it made once, as its route was added, for every request the route
/// answers.
///
/// Every extractor says it, as [`Extract::wiring`](crate::Extract::wiring).
/// One that reads the request alone says [`Wiring::nothing`]; one that
/// reads what an admission, middleware or its route put beside the request
/// says [`Wiring::of`] that; and one made of others says what they say:
///
/// ```
/// use std::sync::Arc;
/// use std::task::Poll;
///
/// use http::StatusCode;
/// use http::request::Parts;
/// use lunarlight_moth::{
///     Answer, Answered, App, Before, Extract, Incoming, Need, Refusal, Runs, Wiring,
/// };
///
/// /// The tenant a request is for, which [`Tenants`] puts beside it.
/// #[derive(Clone)]
/// struct Tenant(String);
///
/// /// Middleware that reads the tenant of each request.
/// struct Tenants;
///
/// impl Before for Tenants {
///     fn before(&self, request: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
///         let named = request.headers.get("x-tenant");
///         let tenant = named.and_then(|name| name.to_str().ok()).map(str::to_owned);
///         std::future::ready(match tenant {
///             Some(tenant) => {
///                 request.extensions.insert(Tenant(tenant));
///                 Ok(())
///             }
///             None => Err(StatusCode::BAD_REQUEST.answer()),
///         })
///     }
/// }
///
/// impl Tenant {
///     /// What gives a request its tenant.
///     fn need() -> Need {
///         Need::middleware::<Tenants>("a tenant", "the middleware `Tenants`")
///     }
/// }
///
/// impl<C> Extract<C> for Tenant {
///     type Refused = Refusal;
///
///     fn wiring() -> Wiring {
///         Wiring::of(Self::need())
///     }
///
///     fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
///         let found = incoming.extensions().get::<Self>().cloned();
///         found.ok_or_else(|| Refusal::Unwired { need: Self::need() })
///     }
/// }
///
/// async fn home(Tenant(name): Tenant) -> String {
///     name
/// }
///
/// let wired = App::new(()).before(Tenants).get("/", home)?;
/// assert!(matches!(lunarlight_port::poll_once(wired.start(Runs::nothing())), Poll::Ready(Ok(_))));
///
/// let bare = App::new(()).get("/", home)?;
/// let Poll::Ready(Err(refused)) = lunarlight_port::poll_once(bare.start(Runs::nothing())) else {
///     return Err("nothing gives the route its tenant".into());
/// };
/// assert_eq!(refused.kind(), "unwired");
/// assert_eq!(
///     refused.to_string(),
///     "the application lacks what its routes take: \
///      GET / takes a tenant, which the middleware `Tenants` gives"
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub struct Wiring {
    pub(crate) needs: Vec<Need>,
    /// What is read where the application has what gives it.
    pub(crate) reads: Vec<Need>,
    /// What is needed of a route whose method changes something, and of no
    /// other.
    pub(crate) changing: Vec<Need>,
    /// The type of each thing the route's own extractors give, whose
    /// [`Need::given`] is met wherever it is said.
    pub(crate) meets: Vec<TypeId>,
    /// Whether it is the wiring of what holds a connection open, which a
    /// page of another site opens with a `GET` and its cookies.
    pub(crate) held: bool,
    pub(crate) kept: Vec<Put>,
}

impl Wiring {
    /// The wiring of an extractor that reads the request and the context
    /// alone, which nothing else has to give it.
    pub const fn nothing() -> Self {
        Self {
            needs: Vec::new(),
            reads: Vec::new(),
            changing: Vec::new(),
            meets: Vec::new(),
            held: false,
            kept: Vec::new(),
        }
    }

    /// The wiring of an extractor that takes `need`.
    pub fn of(need: Need) -> Self {
        Self {
            needs: vec![need],
            ..Self::nothing()
        }
    }

    /// The wiring of an extractor that reads what `need` says where the
    /// application has what gives it, and does without where it has not: an
    /// application starts either way.
    ///
    /// A check that is stricter for whoever is signed in says so, or a
    /// request whose session nobody looked for reads as one that has none:
    /// [`Need::is_unasked`] tells the two apart.
    pub fn where_given(need: Need) -> Self {
        Self {
            reads: vec![need],
            ..Self::nothing()
        }
    }

    /// The wiring of an extractor that takes `need` of a route whose method
    /// changes something, a `POST` or a `DELETE`, and nothing of one whose
    /// method is safe, a `GET`: what a session read from a cookie asks of a
    /// route that acts on it, as a page of another site can send such a
    /// request with the cookie.
    ///
    /// The fallback answers every method, so it is held to it too. What
    /// another extractor of the same route gives, as [`Wiring::meeting`]
    /// says, meets it.
    pub fn changing(need: Need) -> Self {
        Self {
            changing: vec![need],
            ..Self::nothing()
        }
    }

    /// The same, but meeting each [`Need::given`] of `T` that another
    /// extractor of the same route says: what a check that a route of a kind
    /// must take gives, and the marker that writes at the route that it
    /// goes without one on purpose.
    pub fn meeting<T: 'static>(mut self) -> Self {
        add(&mut self.meets, [TypeId::of::<T>()]);
        self
    }

    /// The same, of a route whose method changes something where `changes`:
    /// what it needs as such a route joins what it needs, but for what its
    /// own extractors meet. Of a route whose method is safe it is dropped.
    pub(crate) fn changes(mut self, changes: bool) -> Self {
        let changing = std::mem::take(&mut self.changing);
        if changes {
            let meets = &self.meets;
            let unmet = changing
                .into_iter()
                .filter(|need| !meets.iter().any(|kind| need.is_given_by(*kind)));
            add(&mut self.needs, unmet.collect::<Vec<_>>());
        }
        self
    }

    /// The same, of a route of `method`, which changes something where it is
    /// not safe.
    pub(crate) fn of_method(self, method: &Method) -> Self {
        self.changes(!method.is_safe())
    }

    /// The same, of what holds a connection open.
    pub(crate) const fn holding(mut self) -> Self {
        self.held = true;
        self
    }

    /// What it needs of a route that changes something that its own
    /// extractors do not meet.
    pub(crate) fn unmet(&self) -> Vec<Need> {
        let meets = &self.meets;
        let unmet = self.changing.iter();
        unmet
            .filter(|need| !meets.iter().any(|kind| need.is_given_by(*kind)))
            .cloned()
            .collect()
    }

    /// The wiring of an extractor that reads the request's whole body, as
    /// [`Incoming::body`](crate::Incoming::body) has it, for `what`: "a CSRF
    /// field", "a form".
    ///
    /// Every route gives it but one that takes its body piece by piece, as a
    /// [`BodyStream`](crate::BodyStream), whose body is not read when the
    /// extractor asks: an application whose route takes both does not start.
    pub fn whole_body(what: &'static str) -> Self {
        Self::of(Need(Asked::Whole {
            way: Way::Body,
            what,
            instead: None,
        }))
    }

    /// The same, where `instead` is the extractor that does as much and reads
    /// none of the body: the refusal of an application that takes this one
    /// beside a [`BodyStream`](crate::BodyStream) names it.
    pub fn whole_body_or(what: &'static str, instead: &'static str) -> Self {
        Self::of(Need(Asked::Whole {
            way: Way::Body,
            what,
            instead: Some(instead),
        }))
    }

    /// The wiring of what keeps an answer whole, for `what`, which one written
    /// piece by piece is not.
    #[cfg(feature = "idempotency")]
    pub(crate) fn whole_answer(what: &'static str) -> Self {
        Self::of(Need(Asked::Whole {
            way: Way::Answer,
            what,
            instead: None,
        }))
    }

    /// Whether it needs the request's body piece by piece.
    pub(crate) fn reads_pieces(&self) -> bool {
        let kind = TypeId::of::<BodyStream>();
        self.needs.iter().any(|need| need.is_given_by(kind))
    }

    /// The same, of a whole route: what it reads whole is met, or, where it is
    /// read or written piece by piece as well, a fault that names both.
    pub(crate) fn settled(mut self) -> Self {
        let given: Vec<TypeId> = self
            .needs
            .iter()
            .filter_map(|need| match &need.0 {
                Asked::Given { kind, .. } => Some(*kind),
                _ => None,
            })
            .collect();
        self.needs = self
            .needs
            .into_iter()
            .filter_map(|need| {
                let Asked::Whole { way, what, instead } = need.0 else {
                    return Some(need);
                };
                let (kind, streamed) = way.streamed();
                given.contains(&kind).then(|| {
                    let both = format!("{streamed} beside {what}, which needs it whole");
                    Need::fault(match instead {
                        Some(instead) => format!("{both}: take {instead}, which reads none of it"),
                        None => both,
                    })
                })
            })
            .collect();
        self
    }

    /// The same, of what is taken of a request before its body is handed
    /// over: what it reads whole is a fault, as nothing gives it.
    pub(crate) fn bodiless(mut self) -> Self {
        for need in &mut self.needs {
            if let Asked::Whole { what, .. } = need.0 {
                *need = Need::fault(format!("{what}, which is read of a body it is not handed"));
            }
        }
        self
    }

    /// This and `other`: what an extractor made of two others needs, a need
    /// of both once.
    pub fn and(mut self, other: Self) -> Self {
        add(&mut self.needs, other.needs);
        add(&mut self.reads, other.reads);
        add(&mut self.changing, other.changing);
        add(&mut self.meets, other.meets);
        self.held |= other.held;
        self.kept.extend(other.kept);
        self
    }

    /// The same, with `value` put beside each request the route answers,
    /// for the extractor to read from its extensions: what is made once,
    /// as the route is added, and is the same for every request, a schema
    /// read say. It is the route's, and gone with its application.
    ///
    /// It is found by its type, so it is of a type of the extractor's own.
    pub fn keeping<T: Clone + Send + Sync + 'static>(mut self, value: T) -> Self {
        self.kept.push(Box::new(move |extensions: &mut Extensions| {
            extensions.insert(value.clone());
        }));
        self
    }

    /// The same, but for each [`Need::given`] of `T`, which the route this is
    /// the wiring of puts beside its requests: what a feature crate says that
    /// adds such a route, with [`App::mounted`](crate::App::mounted).
    pub fn giving<T: 'static>(self) -> Self {
        self.given(TypeId::of::<T>())
    }

    /// The type of each thing whose value beside a request it takes, or
    /// reads where it is given.
    pub(crate) fn asks(&self) -> Vec<TypeId> {
        let named = self.needs.iter().chain(&self.reads);
        named.filter_map(Need::giver).collect()
    }

    /// The same, but for what the type `kind` puts beside each request of
    /// the route.
    pub(crate) fn given(mut self, kind: TypeId) -> Self {
        self.needs.retain(|need| !need.is_given_by(kind));
        self.changing.retain(|need| !need.is_given_by(kind));
        self
    }
}

/// Its needs, and how much it keeps: what is kept is the extractor's.
impl fmt::Debug for Wiring {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Wiring")
            .field("needs", &self.needs)
            .field("reads", &self.reads)
            .field("changing", &self.changing)
            .field("meets", &self.meets.len())
            .field("held", &self.held)
            .field("kept", &self.kept.len())
            .finish()
    }
}

/// What the start holds each route of an application to that a page of
/// another site could reach with the application's cookies: what the
/// application asks of every request that a route which changes something
/// needs, and whether a route that holds a connection is held to the check of
/// where its request came from.
#[derive(Default)]
pub(crate) struct Changes {
    /// What the application's middleware needs of a route that changes
    /// something, which the route's own extractors meet.
    asked: Vec<Need>,
    /// Each route that changes something or holds a connection, in the
    /// order they were added.
    routes: Vec<Changing>,
    /// Whether a page of any origin may open its connections, as
    /// [`App::any_origin`] says.
    pub(crate) any_origin: bool,
}

/// A route as [`Changes`] holds it.
struct Changing {
    /// The route, as [`Unwired`] names it.
    route: String,
    /// What its own extractors meet.
    meets: Vec<TypeId>,
    /// Of a route that holds a connection, what it needs of a change: what
    /// the check of the `Origin` that [`App::listening`] makes meets alone, as
    /// a `GET` that opens one is a safe request that no token is asked of.
    held: Option<Vec<Need>>,
}

impl Changes {
    /// Keeps what `wiring`, of what the application asks of every request,
    /// needs of a route that changes something.
    pub(crate) fn ask(&mut self, wiring: &Wiring) {
        add(&mut self.asked, wiring.unmet());
    }

    /// Keeps the route `route`, wired to `wiring`, where it changes
    /// something, as `changes` says, or holds a connection.
    pub(crate) fn route(&mut self, route: &str, changes: bool, wiring: &Wiring) {
        let held = wiring.held.then(|| wiring.changing.clone());
        if changes || held.is_some() {
            self.routes.push(Changing {
                route: route.to_owned(),
                meets: wiring.meets.clone(),
                held,
            });
        }
    }

    /// Each need of a route that nothing meets: what `first`, taken before a
    /// route is looked for, and the application's middleware ask of a route
    /// that changes something, unless its own extractors meet it; and what a
    /// route that holds a connection needs of a change, unless the
    /// application checks the `Origin`, as `listened` says.
    pub(crate) fn unmet(&self, first: &[Need], listened: bool) -> Vec<Unwired> {
        let mut asked = self.asked.clone();
        add(&mut asked, first.iter().cloned());
        let mut unmet = Vec::new();
        for changing in &self.routes {
            let needs = match &changing.held {
                Some(_) if listened => Vec::new(),
                Some(own) => {
                    let mut needs = own.clone();
                    add(&mut needs, asked.iter().cloned());
                    needs
                }
                None => asked
                    .iter()
                    .filter(|need| !changing.meets.iter().any(|kind| need.is_given_by(*kind)))
                    .cloned()
                    .collect(),
            };
            unmet.extend(Unwired::of(&changing.route, None, needs));
        }
        unmet
    }

    /// Each route that holds a connection, where the application checks no
    /// `Origin`, as `listened` says, and did not say that any may open one.
    pub(crate) fn unguarded(&self, listened: bool) -> Vec<String> {
        if listened || self.any_origin {
            return Vec::new();
        }
        let held = self
            .routes
            .iter()
            .filter(|changing| changing.held.is_some());
        held.map(|changing| changing.route.clone()).collect()
    }
}

/// A route of an application whose handler takes what nothing gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unwired {
    route: String,
    need: Need,
}

impl Unwired {
    /// Each of `needs` that the route `route`, whose template is
    /// `template` where it has one, does not meet itself by the names of
    /// its parameters.
    pub(crate) fn of(
        route: &str,
        template: Option<&PathTemplate>,
        needs: Vec<Need>,
    ) -> impl Iterator<Item = Self> {
        needs
            .into_iter()
            .filter(move |need| template.is_none_or(|template| !need.is_named_by(template)))
            .map(move |need| Self {
                route: route.to_owned(),
                need,
            })
    }

    /// The route, by its method and its whole template, `GET /me`, or `the
    /// fallback`.
    #[must_use]
    pub fn route(&self) -> &str {
        &self.route
    }

    /// What its handler takes that nothing gives.
    #[must_use]
    pub const fn need(&self) -> &Need {
        &self.need
    }
}

impl fmt::Display for Unwired {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} takes {}", self.route, self.need)
    }
}

/// `handler`, each request handed to it with what `kept` puts beside it.
pub(crate) fn keeping<C: 'static>(kept: Vec<Put>, handler: Erased<C>) -> Erased<C> {
    Box::new(move |mut incoming: Incoming, context: &Arc<C>| {
        for put in &kept {
            put(incoming.extensions_mut());
        }
        handler(incoming, context)
    })
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// Whether each of its routes is given what its handler takes: by the
    /// route itself, which was asked as it was added, by an admission,
    /// middleware, readers or a [`Later`](crate::Later) the application took,
    /// before it or after, or by the host
    /// that runs `runs`, which gives it a source of random bytes and says
    /// whether it streams. What is taken before a route is looked for is
    /// given by an admission or that source alone, as nothing else has run.
    ///
    /// # Errors
    ///
    /// [`StartError::Unwired`], with every need nothing meets, in the order
    /// the routes were added; and [`StartError::Unlistened`], with every
    /// route that holds a connection, where the application checks no
    /// `Origin` and did not say that a page of any may open one.
    pub(crate) fn wired(&self, runs: &Runs) -> Result<(), StartError> {
        let first_changing = self.first.as_ref().map(|first| first.changing.as_slice());
        let changed = self
            .changes
            .unmet(first_changing.unwrap_or_default(), self.listens());
        let source = (self.draws() || runs.is_everything()).then(TypeId::of::<Source>);
        let streams = runs
            .is_streaming()
            .then(|| [TypeId::of::<BodyStream>(), TypeId::of::<AnswerStream>()]);
        let first: Vec<TypeId> = self.admissions.kinds().chain(source).collect();
        let readers = self.pipeline.readers.as_ref().map(|(kind, _)| *kind);
        let leaves = self.later.is_some().then(TypeId::of::<Leave>);
        let later = self.middleware.kinds().chain(readers).chain(leaves);
        let later = later.chain(self.features.kinds());
        let given: Vec<TypeId> = first
            .iter()
            .copied()
            .chain(later)
            .chain(streams.into_iter().flatten())
            .collect();
        let unmet = |unwired: &Unwired, given: &[TypeId]| {
            !given.iter().any(|kind| unwired.need.is_given_by(*kind))
        };
        let before = self.first.iter().flat_map(|first| &first.unwired);
        let before = before.filter(|unwired| unmet(unwired, &first));
        let routes = self.unwired.iter().filter(|unwired| unmet(unwired, &given));
        let unwired: Vec<Unwired> = before.chain(routes).cloned().chain(changed).collect();
        if !unwired.is_empty() {
            return Err(StartError::Unwired { unwired });
        }
        let routes = self.changes.unguarded(self.listens());
        if routes.is_empty() {
            Ok(())
        } else {
            Err(StartError::Unlistened { routes })
        }
    }
}

#[cfg(test)]
mod tests;
