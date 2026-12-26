//! A request's body held to its type's schema before a handler reads it,
//! and answered with every place it is off where it is.

use std::any::type_name;
use std::fmt;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex, PoisonError};

use http::StatusCode;
use lunarlight_json::{New, Pointer};
use lunarlight_moth::{Extract, FeatureRefusal, Incoming, Json, Need, Refusal, Wiring};
use lunarlight_schema::{Every, Failure, Schema};

use crate::format::{Unknown, unknown};
use crate::places::{By, Places};
use crate::typed::{Typed, Types};

/// The most places of a body that one answer names.
pub const MOST_PLACES: usize = 32;

/// The most bytes the places of one answer are written in, as JSON. A
/// place is named by the keys of the body that lead to it, which are as
/// long as whoever sent it wrote them, so the places are bounded by their
/// bytes as well as by their number.
pub const MOST_PLACES_BYTES: usize = 16 * 1024;

/// The member of a problem that holds each place a body is off its type.
pub(crate) const ERRORS: &str = "errors";

/// The member of a problem that says whether a body is off at more places
/// than [`ERRORS`] holds.
pub(crate) const ERRORS_CUT: &str = "errors_cut";

/// The member of a place that holds its JSON Pointer in the body.
pub(crate) const POINTER: &str = "pointer";

/// The member of a place that holds the keyword it does not meet, or the
/// kind of the rule it breaks.
pub(crate) const REASON: &str = "reason";

/// The kind of the refusal of a body that is off its type.
pub const INVALID: &str = "invalid_body";

/// The kind of the refusal of a body that could not be held to its type
/// within the limits.
pub const UNCHECKED: &str = "unchecked_body";

/// A JSON body of a `T`, held to `T`'s schema before the handler has it.
///
/// It reads a body as [`Json`] does, by the same rules and with the same
/// refusals: one that is not said to be JSON, is no UTF-8, is no JSON
/// within the application's limits or names a member twice is refused as
/// `Json` refuses it, and is held to nothing.
///
/// A body that is JSON is then held to [`Typed::SCHEMA`], with each type
/// it [uses](Typed::uses) beside it. Where it is off, the request is
/// answered `422` with one problem document that names every place, so
/// that a form shows each field's fault at once:
///
/// ```json
/// {"type":"about:blank","title":"Unprocessable Entity","status":422,
///  "detail":"the body is off its type at 2 places","kind":"invalid_body",
///  "errors":[{"pointer":"/text","reason":"minLength"},
///            {"pointer":"/tags/1","reason":"type"}],
///  "errors_cut":false}
/// ```
///
/// - `errors` holds each place: `pointer`, the JSON Pointer (RFC 6901) of
///   the value in the body, and `reason`, the keyword of the schema it
///   does not meet there. A member that is required and not there is a
///   place of its own, by the pointer it would have, and a member or an
///   item the schema takes none of is one of `additionalProperties` or of
///   `items`. Each place is named once, with the first keyword it does
///   not meet.
/// - `errors_cut` says whether the body is off at more places than
///   `errors` holds: it holds [`MOST_PLACES`] at most, in
///   [`MOST_PLACES_BYTES`] at most, so a body written to be off everywhere
///   costs no more than those.
///
/// A `format` is held as every other keyword is: a string that is not of
/// the format its schema names is a place of the reason `format`, for
/// each of `lunarlight-schema`'s `FORMATS`, an `email` or a `uuid` among
/// them. A place says where and by which keyword, and never what the
/// value was.
///
/// A format no reader knows holds nothing, so a body would pass by a word
/// that is misspelt. A type whose schema, or the schema of a type it uses,
/// names one has therefore no schema a body can be held to: `emali`, or
/// the `int32` of a string. What a schema may name is a string's
/// `FORMATS`, a whole number's width of `lunarlight-codegen`'s `WIDTHS`,
/// which says how a client holds it and holds no value, and a number's
/// `float` or `double`. [`Contract::with`](crate::Contract::with) refuses
/// such a type as the application is built, where the route is described.
/// Where it is not, the application does not start: its start names the
/// route, the format, where it is and the one it most likely meant.
///
/// The refusal is a [`FeatureRefusal`] of the kind [`INVALID`], made of an
/// [`Invalid`], and passes through the application's pipeline as any
/// other: an application that names a code for it answers its own problem
/// with the same two members, and one that takes the problems' stage out
/// answers a bare `422`.
///
/// A pointer is made of the body's own keys, which whoever sent it wrote.
/// It is in the answer, which goes to them, and nowhere else: the
/// refusal's line in the log says how many places are off and never
/// where.
///
/// A body that holds to the schema is read into `T` as `Json` reads it,
/// and one serde does not take is refused as [`Refusal::Unfit`]: the
/// schema and the type then say two things, which is the application's
/// to mend.
///
/// A rule no schema says, an end that is after its start or an address no
/// one has, is one of the route's [`Rules`](crate::Rules), whose places are
/// answered in the same document.
///
/// A route that reads its body so is described with
/// [`Operation::checked`](crate::Operation::checked), and the contract's
/// document then describes the `422` and its two members. Each client
/// reads them from the answer it was refused with, by its `invalid`.
///
/// A body too large to be held to the schema within the schema's limits
/// is answered `422` as well, of the kind [`UNCHECKED`], with no place and
/// `errors_cut` of `true`.
///
/// A type's schema is read once, as the route is added, and is the route's.
/// An application one of whose routes takes a type whose schema cannot be
/// read does not start.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::App;
/// use lunarlight_moth_contract::{Typed, Valid};
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct NewNote {
///     text: String,
/// }
///
/// impl Typed for NewNote {
///     const NAME: &str = "NewNote";
///     const SCHEMA: &str = r#"{"type": "object", "properties": {"text": {"type": "string", "minLength": 1}}, "required": ["text"]}"#;
/// }
///
/// async fn write(Valid(note): Valid<NewNote>) -> String {
///     note.text
/// }
///
/// let app = App::new(()).post("/notes", write)?;
/// let request = http::Request::post("/notes")
///     .header("content-type", "application/json")
///     .body(br#"{"text":""}"#.to_vec())?;
/// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
///     return Err("the handler answers at once".into());
/// };
/// assert_eq!(response.status(), 422);
/// let body = std::str::from_utf8(response.body())?;
/// assert!(body.ends_with(r#""errors":[{"pointer":"/text","reason":"minLength"}],"errors_cut":false}"#));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Valid<T>(pub T);

/// The type it holds alone: its value is the request's, which may carry a
/// credential.
impl<T> fmt::Debug for Valid<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Valid({})", type_name::<T>())
    }
}

/// What a body that is off its type, or breaks a rule of its route, is
/// refused as: how many places of it the answer names, and whether there
/// are more.
///
/// An application names a code for the refusal by it, through
/// [`FeatureRefusal::refused`]. It holds no place: a place is made of the
/// body's own keys, and is in the answer alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Invalid {
    places: usize,
    cut: bool,
    by: By,
}

impl Invalid {
    /// One of `places` that the answer names, and more where `cut`, which
    /// `by` holds the body to be off at.
    pub(crate) const fn new(places: usize, cut: bool, by: By) -> Self {
        Self { places, cut, by }
    }

    /// The refusal of a body that breaks the rule `kind` at `place`: the
    /// one a [`Rules`](crate::Rules) answers, for a handler that finds the
    /// rule broken as it writes.
    ///
    /// Two requests that ask a store at once whether an address is taken
    /// are both told it is not, so a rule decides no race: a unique
    /// constraint of the database does. A handler answers its refusal with
    /// this, under the rule's own kind, and a client reads one document
    /// whichever of the two said it.
    ///
    /// ```
    /// use lunarlight_moth_contract::{Invalid, Pointer};
    ///
    /// let place = Pointer::root().child("address");
    /// let refused = Invalid::by_rule("address_taken", &place);
    /// assert_eq!((refused.kind(), refused.status().as_u16()), ("invalid_body", 422));
    /// assert_eq!(refused.to_string(), "the body breaks the rules of its route at 1 place");
    /// ```
    #[must_use]
    pub fn by_rule(kind: &'static str, place: &Pointer) -> FeatureRefusal {
        let mut places = Places::default();
        places.add(&place.to_string(), kind);
        places.refusal(By::Rules)
    }

    /// Whether the body is of its type and breaks the rules of its route,
    /// and is not off its type.
    #[must_use]
    pub const fn is_ruled(&self) -> bool {
        matches!(self.by, By::Rules)
    }

    /// How many places the answer names.
    #[must_use]
    pub const fn places(&self) -> usize {
        self.places
    }

    /// Whether the body is off at more places than the answer names.
    #[must_use]
    pub const fn is_cut(&self) -> bool {
        self.cut
    }
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let more = if self.cut { "more than " } else { "" };
        let places = if self.places == 1 { "place" } else { "places" };
        let off = match self.by {
            By::Schema => "is off its type",
            By::Rules => "breaks the rules of its route",
        };
        write!(f, "the body {off} at {more}{} {places}", self.places)
    }
}

/// What a body that could not be held to its type within the schema's
/// limits is refused as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Unchecked;

impl fmt::Display for Unchecked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the body cannot be held to its type within the limits")
    }
}

/// Why a type has no schema a body can be held to: the type, by the name
/// its [`Typed`] gives it, and the format that keeps its schema from being
/// one, where that is why.
#[derive(Debug)]
struct Untyped {
    name: &'static str,
    format: Option<Unknown>,
}

impl fmt::Display for Untyped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // One write, so that a writer that fails is met at one place.
        let format = self.format.as_ref();
        let why = format.map(|unknown| format!(": it names the format {unknown}"));
        write!(
            f,
            "the type `{}` has no schema a body can be held to{}",
            self.name,
            why.unwrap_or_default()
        )
    }
}

impl<C, T> Extract<C> for Valid<T>
where
    T: Typed + Send + 'static,
    Json<T>: Extract<C, Refused = Refusal>,
{
    type Refused = Refusal;

    fn wiring() -> Wiring {
        let schema = match read::<T>() {
            Ok(schema) => Wiring::nothing().keeping(Checked::<T>::new(schema)),
            Err(untyped) => Wiring::of(unread(&untyped)),
        };
        <Json<T> as Extract<C>>::wiring().and(schema)
    }

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, Refusal> {
        // A route's rules read the body before its handler does, and hand
        // on the value they passed.
        let passed = incoming.extensions().get::<Passed<T>>();
        if let Some(value) = passed.and_then(Passed::take) {
            return Ok(Self(value));
        }
        let read = Json::<T>::extract(incoming, context);
        // A body `Json` refuses for anything but its fit to `T` is no JSON
        // the application reads, and is held to nothing.
        if !matches!(read, Ok(_) | Err(Refusal::Unfit { .. })) {
            return read.map(|Json(value)| Self(value));
        }
        let text = std::str::from_utf8(incoming.body()).map_err(|_| Refusal::Text)?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let checked = incoming.extensions().get::<Checked<T>>();
        let checked = checked.ok_or_else(|| Refusal::Unwired {
            need: Need::fault("a body held to its type, whose schema its route does not hold"),
        })?;
        match checked.schema.check_every(text, MOST_PLACES) {
            Ok(every) if every.holds() => read.map(|Json(value)| Self(value)),
            Ok(every) => Err(invalid(&every).into()),
            Err(_) => Err(unchecked().into()),
        }
    }
}

/// The schema a body of a `T` is held to, read once as a route that takes
/// a [`Valid<T>`] is added, and put beside each request the route answers.
///
/// A type's schema is a constant of the program, and reading it costs more
/// than checking a small body does, so it is read once. The route holds it,
/// so it is the application's, and no state of the process.
struct Checked<T> {
    schema: Arc<Schema>,
    of: PhantomData<fn() -> T>,
}

impl<T> Checked<T> {
    /// `schema`, which is `T`'s.
    fn new(schema: Schema) -> Self {
        Self {
            schema: Arc::new(schema),
            of: PhantomData,
        }
    }
}

/// The one schema, whatever `T` is.
impl<T> Clone for Checked<T> {
    fn clone(&self) -> Self {
        Self {
            schema: Arc::clone(&self.schema),
            of: PhantomData,
        }
    }
}

/// A body a route's [`Rules`](crate::Rules) read and passed, put beside its
/// request for the first [`Valid`] of its handler to take, so that it is
/// read once. Whatever takes it after that reads the body itself.
pub(crate) struct Passed<T>(Arc<Mutex<Option<T>>>);

impl<T> Passed<T> {
    /// `value`, not taken yet.
    pub(crate) fn new(value: T) -> Self {
        Self(Arc::new(Mutex::new(Some(value))))
    }

    /// The value, where nothing took it.
    fn take(&self) -> Option<T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// The one value, whatever `T` is.
impl<T> Clone for Passed<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

/// What a route is not given where `untyped` says why the type of its body
/// has no schema.
fn unread(untyped: &Untyped) -> Need {
    Need::fault(format!("a body held to its type, and {untyped}"))
}

/// `T`'s schema read, with each type it uses under its name in `$defs`,
/// as the contract holds them: none where two of them have one name, one
/// names a format the contract does not know, or the document is no
/// schema.
///
/// It asserts its formats. A schema reads `format` as a word about a
/// value until it is asked to hold it, and a body that says it is an
/// address and is none is one the handler was promised it would not see.
/// A format it would hold nothing by is refused here as a contract refuses
/// it, so that a body is never passed by a word that is misspelt.
fn read<T: Typed + ?Sized>() -> Result<Schema, Untyped> {
    let untyped = |format| Untyped {
        name: T::NAME,
        format,
    };
    let mut types = Types::default();
    types.add::<T>();
    if !types.doubled.is_empty() {
        return Err(untyped(None));
    }
    let misnamed = types
        .held
        .iter()
        .find_map(|(name, schema)| unknown(name, schema));
    if let Some(misnamed) = misnamed {
        return Err(untyped(Some(misnamed)));
    }
    let token = Pointer::root().child(T::NAME);
    let place = format!("#/$defs{token}");
    let members = types
        .held
        .iter()
        .map(|(name, schema)| (name.as_str(), New::Raw(schema)));
    let text = New::Object(vec![
        ("$ref", New::String(&place)),
        ("$defs", New::Object(members.collect())),
    ])
    .compact();
    Schema::read(&text)
        .map(Schema::asserting_formats)
        .map_err(|_| untyped(None))
}

/// The refusal of a body that is off at `every`'s places.
fn invalid(every: &Every) -> FeatureRefusal {
    let mut places = Places::default();
    for place in every.places() {
        places.add(place.pointer(), reason(place.failure()));
    }
    if every.is_cut() {
        places.cut();
    }
    places.refusal(By::Schema)
}

/// The keywords whose schemas are each under a name or an index, so that
/// the token after one in a schema's pointer is no keyword.
const KEYED: [&str; 8] = [
    "properties",
    "patternProperties",
    "dependentSchemas",
    "$defs",
    "prefixItems",
    "allOf",
    "anyOf",
    "oneOf",
];

/// The keywords that take no member or no item where their schema is
/// `false`.
const CLOSING: [&str; 2] = ["additionalProperties", "items"];

/// The keyword a place does not meet, as an answer names it: the
/// failure's own, but for a member or an item that is off the schema
/// `false`, which is one the schema takes none of, named by the keyword
/// that says so.
fn reason(failure: &Failure) -> &'static str {
    let keyword = failure.keyword();
    if keyword != "false" {
        return keyword;
    }
    // Whether the token is a name or an index under the keyword before
    // it, and the keyword that closes, where the last token is one. A
    // pointer's tokens are what its `/` part, and what is before the
    // first is empty: none is unescaped, as no keyword here holds what a
    // pointer escapes.
    let mut under = false;
    let mut closing = None;
    for token in failure.at().split('/') {
        closing = CLOSING
            .into_iter()
            .find(|closing| !under && *closing == token);
        under = !under && KEYED.contains(&token);
    }
    closing.unwrap_or(keyword)
}

/// The refusal of a body that could not be held to its type within the
/// schema's limits: no place is known, and there may be any number.
fn unchecked() -> FeatureRefusal {
    FeatureRefusal::new(Unchecked, UNCHECKED, StatusCode::UNPROCESSABLE_ENTITY)
        .explained(
            "The request's body could not be checked against the type the route reads.",
            "Nothing was done: the body is larger or deeper than a body of its type is checked within.",
            "Send a smaller body.",
        )
        .member(ERRORS, &New::Array(Vec::new()))
        .member(ERRORS_CUT, &New::Bool(true))
}

#[cfg(test)]
mod tests;
