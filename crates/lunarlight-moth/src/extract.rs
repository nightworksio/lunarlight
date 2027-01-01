//! What a handler takes, from its request and from the application's
//! context: each argument of a handler is one.

use std::convert::Infallible;
use std::fmt;
use std::ops::Deref;
use std::str::FromStr;
use std::sync::Arc;

use http::{HeaderMap, Method, Request, Uri, Version};
use lunarlight_http::Headers;
use lunarlight_http::form::{Form, Limits as FormLimits};
use lunarlight_http::percent::decode_text;

use crate::answer::Answer;
use crate::ids::RequestId;
use crate::incoming::{Incoming, borrowed, named};
use crate::log::Logger;
use crate::param::decoded;
use crate::peer::Peer;
use crate::refusal::Refusal;
use crate::wiring::Wiring;

/// What a handler takes as an argument, from the request its route answers
/// and the application's context `C`.
///
/// Taking one reads what the request holds and does not wait: whatever has
/// to wait, a session looked up in a store, is the pipeline's to do before
/// the handler is called, and is read here from what it left beside the
/// request.
pub trait Extract<C>: Sized {
    /// What the request is answered with where it cannot be taken: a
    /// [`Refusal`], or [`Infallible`] where it always can.
    type Refused: Answer;

    /// What something else has to give it, and what it makes once for every
    /// request: the application asks it as each route is added, and does
    /// not start where a route's handler takes what nothing gives.
    ///
    /// An extractor that takes something put beside the request by an
    /// admission, by middleware or by the way its route was added names it
    /// here, and one that hands the request to another extractor says that
    /// one's. One that reads the request and the context alone says
    /// [`Wiring::nothing`].
    fn wiring() -> Wiring;

    /// It, taken from `incoming` and `context`.
    ///
    /// # Errors
    ///
    /// [`Extract::Refused`], which answers the request in the handler's
    /// place, where the request does not hold it.
    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, Self::Refused>;
}

/// A context that holds a `T`, a port or a part of the config, which a
/// handler asks for as a [`Part<T>`].
///
/// A handler that asks for a part the context does not hold does not
/// build: the compiler checks every wire, and nothing is looked up by its
/// type while the application runs.
pub trait Holds<T> {
    /// The part, as a handler is given it. A port held in an `Arc` is
    /// handed over as a clone of the `Arc`.
    fn part(&self) -> T;
}

/// A part of the application's context, asked for by its type, which the
/// context [`Holds`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Part<T>(pub T);

impl<C: Holds<T>, T> Extract<C> for Part<T> {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(_: &Incoming, context: &Arc<C>) -> Result<Self, Infallible> {
        Ok(Self(context.part()))
    }
}

/// The context whole, for a handler that reads more of it than a part.
impl<C> Extract<C> for Arc<C> {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(_: &Incoming, context: &Arc<C>) -> Result<Self, Infallible> {
        Ok(Arc::clone(context))
    }
}

impl<C> Extract<C> for Method {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.method().clone())
    }
}

impl<C> Extract<C> for Uri {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.uri().clone())
    }
}

impl<C> Extract<C> for Version {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.version())
    }
}

/// The headers as the `http` crate holds them.
impl<C> Extract<C> for HeaderMap {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.headers().clone())
    }
}

/// The headers as `lunarlight-http` holds headers received, each value a
/// secret but those [`App::showing`](crate::App::showing) says are shown:
/// what a verifier of a webhook's signature reads, and what a handler prints.
impl<C> Extract<C> for Headers {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.received())
    }
}

/// The request's id, where the application gives requests one.
impl<C> Extract<C> for Option<RequestId> {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.id().cloned())
    }
}

/// The client the request came from, where its host knows it.
impl<C> Extract<C> for Option<Peer> {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.extensions().get::<Peer>().copied())
    }
}

/// What the handler logs through, each line the request's.
impl<C> Extract<C> for Logger {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.logger().clone())
    }
}

/// The values of the route's parameters, each decoded from the way the
/// path writes it, by the names the route's template gives them.
///
/// A value is decoded strictly, as `lunarlight-http`'s `decode_text`
/// decodes one: a `%` that starts no escape, or bytes that are no UTF-8,
/// refuse the request as [`Refusal::Parameter`], so a value is one text and
/// is never read two ways. So does a value that holds a control character,
/// which no route means.
///
/// A decoded value may hold a `/`, a `\` or a `..` its path could not, as
/// [`Param`](crate::Param) says: a value that names a file is read as a
/// [`Segment`](crate::Segment).
///
/// It is for a handler that reads whatever its route names. One that reads
/// a parameter it knows takes a [`Param`](crate::Param), which a route that
/// does not name it is refused for before it is served.
#[derive(Clone, PartialEq, Eq)]
pub struct Path {
    values: Vec<(String, String)>,
}

impl Path {
    /// The value of the parameter `name`; none where the route has no such
    /// parameter.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        named(&self.values, name)
    }

    /// Each parameter's name and value, in the order the template names
    /// them.
    pub fn values(&self) -> impl Iterator<Item = (&str, &str)> {
        borrowed(&self.values)
    }
}

/// The names alone: a value of a path may be a token.
impl fmt::Debug for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Path")
            .field(&self.values.iter().map(|(name, _)| name).collect::<Vec<_>>())
            .finish()
    }
}

impl<C> Extract<C> for Path {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let mut values = Vec::new();
        for (name, written) in incoming.values() {
            values.push((name.to_owned(), decoded(name, written)?));
        }
        Ok(Self { values })
    }
}

/// The query, read as `lunarlight-http` reads a form: pairs of a name and
/// a value parted by `&`, each a name, `=` and the value, or a name alone
/// with an empty value, with `+` read as a space and each escape decoded.
///
/// It is read strictly first: a `%` that starts no escape, or a name or a
/// value whose bytes are no UTF-8, refuses the request as
/// [`Refusal::Query`], so a value is one text and is never read two ways;
/// a form's own reader would take such a `%` as itself and such bytes as
/// U+FFFD. So is a query of more fields than the form's reader reads by
/// its own limits. A request with no query has one with no pairs.
///
/// A name given more than once is kept as often as it is given, in
/// order, and [`Query::all`] reads each; where one value is asked for, by
/// [`Query::get`] or [`Query::parse`], a name given twice is refused as
/// [`Refusal::Repeated`], as which of the two is meant cannot be told, and
/// one reader of the query would take the first and another the last.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Query {
    form: Form,
}

impl Query {
    /// The value of `name`; none where the query has none.
    ///
    /// # Errors
    ///
    /// [`Refusal::Repeated`] where the query gives `name` more than once.
    pub fn get(&self, name: &str) -> Result<Option<&str>, Refusal> {
        let value = self.form.get(name).map_err(|_| Refusal::Repeated {
            name: name.to_owned(),
        })?;
        Ok(value.map(|value| value.expose().as_str()))
    }

    /// Every value of `name`, in the order the query writes them.
    pub fn all<'q>(&'q self, name: &'q str) -> impl Iterator<Item = &'q str> {
        self.form.all(name).map(|value| value.expose().as_str())
    }

    /// The value of `name`, read as a `T`.
    ///
    /// # Errors
    ///
    /// [`Refusal::Missing`] where the query has no value of `name`,
    /// [`Refusal::Repeated`] where it gives `name` more than once, and
    /// [`Refusal::Unreadable`] where its value is not a `T`.
    pub fn parse<T: FromStr>(&self, name: &str) -> Result<T, Refusal> {
        self.parse_optional(name)?.ok_or_else(|| Refusal::Missing {
            name: name.to_owned(),
        })
    }

    /// The value of `name`, read as a `T`, where the query has one.
    ///
    /// # Errors
    ///
    /// [`Refusal::Repeated`] where the query gives `name` more than once,
    /// and [`Refusal::Unreadable`] where its value is not a `T`.
    pub fn parse_optional<T: FromStr>(&self, name: &str) -> Result<Option<T>, Refusal> {
        self.get(name)?.map(|value| read(name, value)).transpose()
    }

    /// Each name and value, in the order the query writes them.
    pub fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.form
            .fields()
            .map(|(name, value)| (name, value.expose().as_str()))
    }

    /// The first name, in the order written, that the query gives more
    /// than once, or none where it gives each once: for a handler that
    /// refuses a query any name of which is given twice.
    #[must_use]
    pub fn repeated(&self) -> Option<&str> {
        self.form.repeated()
    }
}

/// The names alone: a value of a query may be a token.
impl fmt::Debug for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Query")
            .field(&self.form.fields().map(|(name, _)| name).collect::<Vec<_>>())
            .finish()
    }
}

impl<C> Extract<C> for Query {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let written = incoming.uri().query().unwrap_or_default();
        // A form's reader takes a `%` that starts no escape as itself, and
        // bytes that are no UTF-8 as U+FFFD; the query is refused for
        // either first. Read whole, with `+` a space, it decodes strictly
        // where each name and value does: an escape holds no `&` or `=`,
        // and no character of UTF-8 holds an ASCII byte.
        decode_text(&written.replace('+', " ")).map_err(|_| Refusal::Query)?;
        let form = Form::read(written.as_bytes(), FormLimits::new()).map_err(|_| Refusal::Query)?;
        Ok(Self { form })
    }
}

/// The request's whole body, as bytes.
///
/// It is the bytes the request holds, and no copy of them, so a body of many
/// mebibytes is in memory once however many of a handler's arguments take
/// it. It is read as a slice, and [`into_vec`](Self::into_vec) hands the
/// bytes over.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Body(Arc<Vec<u8>>);

impl Body {
    /// Its bytes, as a vector: the request's own where nothing else holds
    /// them, as in a handler that took them once, and otherwise a copy.
    #[must_use]
    pub fn into_vec(self) -> Vec<u8> {
        Arc::unwrap_or_clone(self.0)
    }
}

impl Deref for Body {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0
    }
}

impl AsRef<[u8]> for Body {
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl From<Vec<u8>> for Body {
    fn from(bytes: Vec<u8>) -> Self {
        Self(Arc::new(bytes))
    }
}

/// Its length alone: a body may carry a credential.
impl fmt::Debug for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Body({} bytes)", self.len())
    }
}

impl<C> Extract<C> for Body {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::whole_body("its body as bytes")
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.held_body().clone())
    }
}

/// The request whole, its head, what was put beside it and its body, as the
/// `http` crate holds one: for a handler that hands it on, as one before
/// another service does, or that answers more than one path or method.
///
/// Its head is a copy, and its body the request's own. It shows its headers
/// where it is printed, a credential among them as well.
impl<C> Extract<C> for Request<Body> {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::whole_body("the whole request")
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        let body = incoming.held_body().clone();
        Ok(Self::from_parts(incoming.parts().clone(), body))
    }
}

/// The request's whole body, as UTF-8 text; a body that is not refuses
/// the request as [`Refusal::Text`]. The text is the handler's own, a copy
/// of the body; a handler that reads a long one takes [`Body`].
#[derive(Clone, PartialEq, Eq)]
pub struct Text(pub String);

/// Its length alone: a body may carry a credential.
impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Text({} bytes)", self.0.len())
    }
}

impl<C> Extract<C> for Text {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::whole_body("its body as text")
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        String::from_utf8(incoming.body().to_vec())
            .map(Self)
            .map_err(|_| Refusal::Text)
    }
}

/// `value`, the value of `name`, read as a `T`.
pub(crate) fn read<T: FromStr>(name: &str, value: &str) -> Result<T, Refusal> {
    value.parse().map_err(|_| Refusal::Unreadable {
        name: name.to_owned(),
    })
}

#[cfg(test)]
mod tests;
