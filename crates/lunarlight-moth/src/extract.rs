//! What a handler takes, from its request and from the application's
//! context: each argument of a handler is one.

use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use http::{HeaderMap, Method, Uri, Version};
use lunarlight_http::Headers;
use lunarlight_http::percent::decode_text;

use crate::answer::Answer;
use crate::ids::RequestId;
use crate::incoming::{Incoming, borrowed, named};
use crate::log::Logger;
use crate::refusal::Refusal;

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

    fn extract(_: &Incoming, context: &Arc<C>) -> Result<Self, Infallible> {
        Ok(Self(context.part()))
    }
}

/// The context whole, for a handler that reads more of it than a part.
impl<C> Extract<C> for Arc<C> {
    type Refused = Infallible;

    fn extract(_: &Incoming, context: &Arc<C>) -> Result<Self, Infallible> {
        Ok(Arc::clone(context))
    }
}

impl<C> Extract<C> for Method {
    type Refused = Infallible;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.method().clone())
    }
}

impl<C> Extract<C> for Uri {
    type Refused = Infallible;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.uri().clone())
    }
}

impl<C> Extract<C> for Version {
    type Refused = Infallible;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.version())
    }
}

/// The headers as the `http` crate holds them.
impl<C> Extract<C> for HeaderMap {
    type Refused = Infallible;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.headers().clone())
    }
}

/// The headers as `lunarlight-http` holds headers received, each value a
/// secret unless its name is known to carry none: what a verifier of a
/// webhook's signature reads.
impl<C> Extract<C> for Headers {
    type Refused = Infallible;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(Self::from(incoming.headers()))
    }
}

/// The request's id, where the application gives requests one.
impl<C> Extract<C> for Option<RequestId> {
    type Refused = Infallible;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(incoming.id().cloned())
    }
}

/// What the handler logs through, each line the request's.
impl<C> Extract<C> for Logger {
    type Refused = Infallible;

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
/// is never read two ways.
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

    /// The value of the parameter `name`, read as a `T`.
    ///
    /// # Errors
    ///
    /// [`Refusal::Unreadable`] where the value is not a `T`, and
    /// [`Refusal::Unnamed`] where the route has no such parameter, which is
    /// the application's fault and answers `500`.
    pub fn parse<T: FromStr>(&self, name: &str) -> Result<T, Refusal> {
        let value = self.get(name).ok_or_else(|| Refusal::Unnamed {
            name: name.to_owned(),
        })?;
        read(name, value)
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

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let mut values = Vec::new();
        for (name, written) in incoming.values() {
            let value = decode_text(written).map_err(|_| Refusal::Parameter {
                name: name.to_owned(),
            })?;
            values.push((name.to_owned(), value));
        }
        Ok(Self { values })
    }
}

/// The query, read as a form is: pairs of a name and a value parted by
/// `&`, each a name, `=` and the value, or a name alone with an empty
/// value, with `+` read as a space and each escape decoded strictly.
///
/// A name or a value that does not decode to one text refuses the request
/// as [`Refusal::Query`]. A request with no query has one with no pairs.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Query {
    pairs: Vec<(String, String)>,
}

impl Query {
    /// The first value of `name`; none where the query has none.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        named(&self.pairs, name)
    }

    /// Every value of `name`, in the order the query writes them.
    pub fn all<'q>(&'q self, name: &'q str) -> impl Iterator<Item = &'q str> {
        self.pairs
            .iter()
            .filter(move |(named, _)| named == name)
            .map(|(_, value)| value.as_str())
    }

    /// The first value of `name`, read as a `T`.
    ///
    /// # Errors
    ///
    /// [`Refusal::Missing`] where the query has no value of `name`, and
    /// [`Refusal::Unreadable`] where its value is not a `T`.
    pub fn parse<T: FromStr>(&self, name: &str) -> Result<T, Refusal> {
        self.parse_optional(name)?.ok_or_else(|| Refusal::Missing {
            name: name.to_owned(),
        })
    }

    /// The first value of `name`, read as a `T`, where the query has one.
    ///
    /// # Errors
    ///
    /// [`Refusal::Unreadable`] where its value is not a `T`.
    pub fn parse_optional<T: FromStr>(&self, name: &str) -> Result<Option<T>, Refusal> {
        self.get(name).map(|value| read(name, value)).transpose()
    }

    /// Each name and value, in the order the query writes them.
    pub fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        borrowed(&self.pairs)
    }
}

/// The names alone: a value of a query may be a token.
impl fmt::Debug for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Query")
            .field(&self.pairs.iter().map(|(name, _)| name).collect::<Vec<_>>())
            .finish()
    }
}

impl<C> Extract<C> for Query {
    type Refused = Refusal;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let written = incoming.uri().query().unwrap_or_default();
        let mut pairs = Vec::new();
        for pair in written.split('&').filter(|pair| !pair.is_empty()) {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            pairs.push((form_text(name)?, form_text(value)?));
        }
        Ok(Self { pairs })
    }
}

/// A name or a value of a form, as text: `+` a space, and each escape
/// decoded strictly.
fn form_text(written: &str) -> Result<String, Refusal> {
    decode_text(&written.replace('+', " ")).map_err(|_| Refusal::Query)
}

/// The request's whole body, as bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct Body(pub Vec<u8>);

/// Its length alone: a body may carry a credential.
impl fmt::Debug for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Body({} bytes)", self.0.len())
    }
}

impl<C> Extract<C> for Body {
    type Refused = Infallible;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(Self(incoming.body().to_vec()))
    }
}

/// The request's whole body, as UTF-8 text; a body that is not refuses
/// the request as [`Refusal::Text`].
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

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        String::from_utf8(incoming.body().to_vec())
            .map(Self)
            .map_err(|_| Refusal::Text)
    }
}

/// `value`, the value of `name`, read as a `T`.
fn read<T: FromStr>(name: &str, value: &str) -> Result<T, Refusal> {
    value.parse().map_err(|_| Refusal::Unreadable {
        name: name.to_owned(),
    })
}

#[cfg(test)]
mod tests;
