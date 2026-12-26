//! Rules of the application's own over a body that is of its type, which
//! the route names and which are answered beside the schema's.

use std::fmt;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use lunarlight_json::Pointer;
use lunarlight_moth::{
    Answer, Answered, Answering, Extract, Handler, Holds, Incoming, Refusal, Wiring,
};
use lunarlight_port::Boxed;
use lunarlight_schema::KEYWORDS;

use crate::error::{Error, Kind};
use crate::places::{By, Places};
use crate::valid::{Passed, Valid};

/// The reason of a place whose schema is `false`, which is no keyword and
/// names no rule either.
const NEVER: &str = "false";

/// The places a rule finds a body off at, each named for the rule's own
/// kind.
///
/// A rule says where and never what: the kind of a place is the one the
/// route gave the rule, and a [`Pointer`] is made of the names of the
/// body's members, so an answer holds nothing of a value unless a rule
/// makes a pointer of one.
pub struct Faults {
    kind: &'static str,
    places: Places,
}

impl Faults {
    /// No place found yet.
    fn new() -> Self {
        Self {
            kind: "",
            places: Places::default(),
        }
    }

    /// Names `place` as one that breaks the rule: `Pointer::root()` where
    /// it is the body as a whole that does. A place past as many as one
    /// answer holds, [`MOST_PLACES`](crate::MOST_PLACES), is counted as
    /// more and not named.
    pub fn at(&mut self, place: &Pointer) {
        self.places.add(&place.to_string(), self.kind);
    }

    /// What the request is answered with, where a rule is broken.
    fn refused(&self) -> Option<Answered> {
        let refusal = || self.places.refusal(By::Rules).answer();
        (!self.places.is_empty()).then(refusal)
    }
}

/// How many places it names: a pointer is made of the body's own keys.
impl fmt::Debug for Faults {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Faults")
            .field("places", &self.places.named())
            .field("cut", &self.places.is_cut())
            .finish_non_exhaustive()
    }
}

/// A rule that asks something, and so waits: whether an address is taken,
/// which a store knows.
///
/// What it asks is a part of the application's context, which
/// [`Rules::asks`] has the context [`Hold`](Holds), as a handler's
/// [`Part`](lunarlight_moth::Part) does. A rule is handed that part alone,
/// and an application whose context does not hold it does not build.
///
/// It answers at the time it is asked, and another request may take the
/// address a moment after. What decides such a race is a unique constraint
/// of the database, whose refusal a handler answers with
/// [`Invalid::by_rule`](crate::Invalid::by_rule).
pub trait Ask<T>: Send + Sync + 'static {
    /// What it asks: a port, or a part of the config.
    type Part: Send + 'static;

    /// What the request is answered with where the rule could not be
    /// asked, as a handler answers a failure of its own: a status, a
    /// problem of the application's. It is no refusal of the body, so it
    /// is a `503` or a `500` and never a `422`.
    type Failed: Answer;

    /// Asks `part` whether `value` holds, and names in `faults` each place
    /// it does not.
    ///
    /// # Errors
    ///
    /// [`Ask::Failed`] where it could not be told.
    fn ask<'a>(
        &'a self,
        part: Self::Part,
        value: &'a T,
        faults: &'a mut Faults,
    ) -> Asking<'a, Self::Failed>;
}

/// What a rule is asking: a future that can be sent, of whether it could be
/// told, which the route waits for.
///
/// A rule is the application's own code and no port of the outside world,
/// with a `Dyn…` twin and forwards: the port it asks is its
/// [`Part`](Ask::Part). So its future is a type of its own, which holds the
/// rule, the value and the places for as long as it runs.
pub struct Asking<'a, E>(Boxed<'a, Result<(), E>>);

impl<'a, E> Asking<'a, E> {
    /// The asking `future` does.
    #[must_use]
    pub fn new(future: impl Future<Output = Result<(), E>> + Send + 'a) -> Self {
        Self(Box::pin(future))
    }
}

impl<E> Future for Asking<'_, E> {
    type Output = Result<(), E>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        self.0.as_mut().poll(context)
    }
}

/// A future shows nothing of what it does.
impl<E> fmt::Debug for Asking<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Asking").finish_non_exhaustive()
    }
}

/// A rule that asks, with its type forgotten.
trait Asked<C, T>: Send + Sync {
    /// Asks what `context` holds of `value`: what the request is answered
    /// with where it could not be asked.
    fn asked<'a>(
        &'a self,
        context: &C,
        value: &'a T,
        faults: &'a mut Faults,
    ) -> Boxed<'a, Option<Answered>>;
}

impl<C, T, A> Asked<C, T> for A
where
    A: Ask<T>,
    C: Holds<A::Part>,
    T: Sync,
{
    fn asked<'a>(
        &'a self,
        context: &C,
        value: &'a T,
        faults: &'a mut Faults,
    ) -> Boxed<'a, Option<Answered>> {
        let part = context.part();
        Box::pin(async move {
            self.ask(part, value, faults)
                .await
                .err()
                .map(Answer::answer)
        })
    }
}

/// A rule that asks, of any type.
type Asker<C, T> = Box<dyn Asked<C, T>>;

/// A rule over the value alone.
type Held<T> = Box<dyn Fn(&T, &mut Faults) + Send + Sync>;

/// The rules a route holds its body to once it is of its type, in the
/// order they are written: what no schema says.
///
/// - A rule that [`holds`](Self::holds) is a function of the value alone:
///   an end is after its start.
/// - A rule that [`asks`](Self::asks) is an [`Ask`], which waits for a part
///   of the context: an address is not taken.
///
/// Each is given a kind, a word of the application's in `snake_case`, which
/// is the `reason` of each place it names, where the schema's is a keyword.
/// The answer is the document [`Valid`] answers, with the same members and
/// the same bounds, so a client reads one list of places:
///
/// ```json
/// {"type":"about:blank","title":"Unprocessable Entity","status":422,
///  "detail":"the body breaks the rules of its route at 1 place",
///  "kind":"invalid_body",
///  "errors":[{"pointer":"/address","reason":"address_taken"}],
///  "errors_cut":false}
/// ```
///
/// # What runs, and when
///
/// 1. The body is read and held to its schema. One that is off it is
///    refused as [`Valid`] refuses it, and no rule runs: a rule is written
///    over a value of the type, and there is none.
/// 2. Every rule that holds runs, though one before it named a place, so
///    that a form shows each at once.
/// 3. Where none named a place, the rules that ask are asked in turn. A
///    body that is refused already is no reason to ask a store, which each
///    request would then make it answer. Each is asked though one before it
///    named a place, until an answer holds as many places as it can.
/// 4. The handler is called, and its [`Valid`] is the value the rules
///    passed, which is not read again.
///
/// A rule that could not be asked answers the request with its
/// [`Ask::Failed`], and what the others named is not said: the body is not
/// known to be off.
///
/// The rules run before any argument of the handler is taken, and after
/// the application's admissions and middleware, so a request that is not
/// let in asks nothing.
///
/// Nothing finds a rule but the route that names it, with
/// [`before`](Self::before):
///
/// ```
/// use std::sync::Arc;
///
/// use http::StatusCode;
/// use lunarlight_moth::{App, Holds};
/// use lunarlight_moth_contract::{Ask, Asking, Faults, Pointer, Rules, Typed, Valid};
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Booking {
///     room: String,
///     start: u32,
///     end: u32,
/// }
///
/// impl Typed for Booking {
///     const NAME: &str = "Booking";
///     const SCHEMA: &str = r#"{"type": "object", "properties": {"room": {"type": "string"}, "start": {"type": "integer"}, "end": {"type": "integer"}}, "required": ["room", "start", "end"]}"#;
/// }
///
/// /// The rooms that are taken, as a store holds them.
/// struct Rooms(Vec<String>);
///
/// /// The application's context.
/// struct Hotel {
///     rooms: Arc<Rooms>,
/// }
///
/// impl Holds<Arc<Rooms>> for Hotel {
///     fn part(&self) -> Arc<Rooms> {
///         Arc::clone(&self.rooms)
///     }
/// }
///
/// /// The rule that a room is free.
/// struct Free;
///
/// impl Ask<Booking> for Free {
///     type Part = Arc<Rooms>;
///     type Failed = StatusCode;
///
///     fn ask<'a>(
///         &'a self,
///         rooms: Arc<Rooms>,
///         booking: &'a Booking,
///         faults: &'a mut Faults,
///     ) -> Asking<'a, StatusCode> {
///         Asking::new(async move {
///             if rooms.0.contains(&booking.room) {
///                 faults.at(&Pointer::root().child("room"));
///             }
///             Ok(())
///         })
///     }
/// }
///
/// async fn book(Valid(booking): Valid<Booking>) -> String {
///     booking.room
/// }
///
/// let rules = Rules::<Hotel, Booking>::new()
///     .holds("ends_before_start", |booking, faults| {
///         if booking.end <= booking.start {
///             faults.at(&Pointer::root().child("end"));
///         }
///     })
///     .asks("room_taken", Free);
///
/// let hotel = Hotel { rooms: Arc::new(Rooms(vec!["12".to_owned()])) };
/// let app = App::new(hotel).post("/bookings", rules.before(book)?)?;
///
/// let answer = |body: &str| {
///     let request = http::Request::post("/bookings")
///         .header("content-type", "application/json")
///         .body(body.as_bytes().to_vec())
///         .ok()?;
///     let answered = lunarlight_port::poll_once(app.answer(request));
///     let std::task::Poll::Ready(response) = answered else {
///         return None;
///     };
///     String::from_utf8(response.into_body()).ok()
/// };
/// let early = answer(r#"{"room":"12","start":2,"end":1}"#).ok_or("an answer")?;
/// assert!(early.ends_with(r#""errors":[{"pointer":"/end","reason":"ends_before_start"}],"errors_cut":false}"#));
/// let taken = answer(r#"{"room":"12","start":1,"end":2}"#).ok_or("an answer")?;
/// assert!(taken.ends_with(r#""errors":[{"pointer":"/room","reason":"room_taken"}],"errors_cut":false}"#));
/// assert_eq!(answer(r#"{"room":"14","start":1,"end":2}"#).as_deref(), Some("14"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// A route is described with the kinds of its rules by
/// [`Operation::ruled`](crate::Operation::ruled), so its document names
/// each reason a client can match on.
pub struct Rules<C, T> {
    held: Vec<(&'static str, Held<T>)>,
    asked: Vec<(&'static str, Asker<C, T>)>,
}

impl<C, T> Rules<C, T> {
    /// No rule yet, of a route of an application of the context `C` whose
    /// body is a `T`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            held: Vec::new(),
            asked: Vec::new(),
        }
    }

    /// The rules, and the rule `kind` over the value alone: `rule` names
    /// each place the value breaks it at.
    #[must_use]
    pub fn holds(
        mut self,
        kind: &'static str,
        rule: impl Fn(&T, &mut Faults) + Send + Sync + 'static,
    ) -> Self {
        self.held.push((kind, Box::new(rule)));
        self
    }

    /// The rules, and the rule `kind`, which asks a part of the context.
    /// It is asked after every rule over the value alone, wherever it is
    /// written among them.
    #[must_use]
    pub fn asks<A: Ask<T>>(mut self, kind: &'static str, rule: A) -> Self
    where
        C: Holds<A::Part>,
        T: Sync,
    {
        self.asked.push((kind, Box::new(rule)));
        self
    }

    /// The kind of each rule, in the order they run.
    pub fn kinds(&self) -> impl Iterator<Item = &'static str> {
        let held = self.held.iter().map(|(kind, _)| *kind);
        held.chain(self.asked.iter().map(|(kind, _)| *kind))
    }

    /// `handler`, behind these rules: a handler a route is given as any
    /// other, which holds the request's body to its type and then to each
    /// rule before `handler` is called.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Rule`] where the kind of a rule is not
    /// a word in `snake_case`, or is one a schema's own reason is named
    /// by, `type` or `required`: a client could not tell the two apart.
    pub fn before<H>(self, handler: H) -> Result<Ruled<C, T, H>, Error> {
        kinds(self.kinds())?;
        Ok(Ruled {
            rules: Arc::new(self),
            handler: Arc::new(handler),
        })
    }

    /// What the request is answered with where `value` breaks a rule, or
    /// one could not be asked of `context`: nothing where every rule holds.
    async fn refused(&self, value: &T, context: &C) -> Option<Answered> {
        let mut faults = Faults::new();
        for (kind, rule) in &self.held {
            faults.kind = *kind;
            rule(value, &mut faults);
        }
        if let Some(refused) = faults.refused() {
            return Some(refused);
        }
        for (kind, rule) in &self.asked {
            if faults.places.is_cut() {
                break;
            }
            faults.kind = *kind;
            if let Some(failed) = rule.asked(context, value, &mut faults).await {
                return Some(failed);
            }
        }
        faults.refused()
    }
}

impl<C, T> Default for Rules<C, T> {
    fn default() -> Self {
        Self::new()
    }
}

/// The kind of each rule, in the order they run.
impl<C, T> fmt::Debug for Rules<C, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Rules")?;
        f.debug_list().entries(self.kinds()).finish()
    }
}

/// Whether `kind` names a rule: a small letter, then small letters,
/// digits and `_`, and no reason a schema's own place is named for.
pub(crate) fn named(kind: &str) -> bool {
    let mut bytes = kind.bytes();
    bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        && kind != NEVER
        && !KEYWORDS.contains(&kind)
}

/// Refuses `kinds` where one names no rule.
pub(crate) fn kinds<'k>(mut kinds: impl Iterator<Item = &'k str>) -> Result<(), Error> {
    let misnamed = kinds.find(|kind| !named(kind));
    misnamed.map_or(Ok(()), |kind| Err(Error::new(Kind::Rule, kind)))
}

/// A handler behind the [`Rules`] of its route, as [`Rules::before`]
/// makes one.
pub struct Ruled<C, T, H> {
    rules: Arc<Rules<C, T>>,
    handler: Arc<H>,
}

/// Its rules: a handler is a function, which says nothing.
impl<C, T, H> fmt::Debug for Ruled<C, T, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ruled")
            .field("rules", &self.rules)
            .finish_non_exhaustive()
    }
}

/// Wired to what a [`Valid`] of its body is, and to what the handler
/// behind it is.
impl<C, T, H, Args> Handler<C, Args> for Ruled<C, T, H>
where
    C: Send + Sync + 'static,
    T: Send + Sync + 'static,
    Valid<T>: Extract<C, Refused = Refusal>,
    H: Handler<C, Args>,
{
    fn wiring() -> Wiring {
        <Valid<T> as Extract<C>>::wiring().and(<H as Handler<C, Args>>::wiring())
    }

    fn call(&self, incoming: Incoming, context: &Arc<C>) -> Answering {
        let value = match <Valid<T> as Extract<C>>::extract(&incoming, context) {
            Ok(Valid(value)) => value,
            Err(refused) => return Answering::ready(refused.answer()),
        };
        let rules = Arc::clone(&self.rules);
        let handler = Arc::clone(&self.handler);
        let context = Arc::clone(context);
        Answering::new(async move {
            if let Some(refused) = rules.refused(&value, &context).await {
                return refused;
            }
            let incoming = incoming.beside(Passed::new(value));
            handler.call(incoming, &context).await
        })
    }
}

#[cfg(test)]
mod tests;
