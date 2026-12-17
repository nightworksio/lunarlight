//! The parts of a message a signature covers, and the value each has in a
//! message (RFC 9421, section 2).

use lunarlight_http::Headers;
use lunarlight_http::structured::{Bare, Item, parse_dictionary};
use lunarlight_secret::{Secret, SecretText};

use super::target::Target;
use super::{BaseError, Message, Request};

/// The parameter naming a dictionary field's member.
const KEY: &str = "key";
/// The parameter asking for each field line as a byte sequence.
const BYTES: &str = "bs";
/// The parameter marking a part as the request's, on a response.
const REQUEST: &str = "req";

/// One part of a message a signature covers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Component {
    /// `@method`: the request's method.
    Method,
    /// `@target-uri`: the request's target URI.
    TargetUri,
    /// `@authority`: the request's host, and its port where it is not the
    /// scheme's own.
    Authority,
    /// `@scheme`: the request's scheme.
    Scheme,
    /// `@path`: the request's path.
    Path,
    /// `@query`: the request's query, after a `?`.
    Query,
    /// `@status`: the response's status code.
    Status,
    /// A field, by its lower-case name: every line of it, each trimmed,
    /// joined by `, `.
    Field(String),
    /// `;key`: the member a dictionary field holds under a key, written as
    /// RFC 9651 writes it.
    Member {
        /// The field's lower-case name.
        field: String,
        /// The member's key.
        key: String,
    },
    /// `;bs`: each line of a field as a byte sequence, for a field whose
    /// lines cannot be joined without changing what they say.
    Bytes(String),
    /// `;req`: a part of the request a response answers.
    Request(Box<Self>),
}

impl Component {
    /// Every derived component, each named by a word after `@`. A field
    /// and a member carry a name of their own, so `named` reads them
    /// apart, and the set takes no `named!` of its own.
    const DERIVED: [Self; 7] = [
        Self::Method,
        Self::TargetUri,
        Self::Authority,
        Self::Scheme,
        Self::Path,
        Self::Query,
        Self::Status,
    ];

    /// The field `name`, such as `content-digest`.
    #[must_use]
    pub fn field(name: &str) -> Self {
        Self::Field(name.to_ascii_lowercase())
    }

    /// The part as the request's, for a response that covers the request
    /// it answers.
    #[must_use]
    pub fn of_request(self) -> Self {
        Self::Request(Box::new(self))
    }

    /// Its name in a signature's base and input: `@method`, or a field's
    /// name.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Method => "@method",
            Self::TargetUri => "@target-uri",
            Self::Authority => "@authority",
            Self::Scheme => "@scheme",
            Self::Path => "@path",
            Self::Query => "@query",
            Self::Status => "@status",
            Self::Field(name) | Self::Bytes(name) | Self::Member { field: name, .. } => name,
            Self::Request(component) => component.name(),
        }
    }

    /// It as an item of a signature's input: its name, with `;key`, `;bs`
    /// and `;req` where they apply, in that order.
    #[must_use]
    pub fn identifier(&self) -> Item {
        let mut item = Item::new(Bare::String(self.name().to_owned()));
        let mut part = self;
        let mut requested = false;
        if let Self::Request(inner) = part {
            requested = true;
            part = inner;
        }
        match part {
            Self::Member { key, .. } => {
                item.parameters
                    .push((KEY.to_owned(), Bare::String(key.clone())));
            }
            Self::Bytes(_) => item
                .parameters
                .push((BYTES.to_owned(), Bare::Boolean(true))),
            _ => {}
        }
        if requested {
            item.parameters
                .push((REQUEST.to_owned(), Bare::Boolean(true)));
        }
        item
    }

    /// The part an item of a signature's input names, where it is one
    /// this crate derives: `@query-param`, `@request-target` and the `sf`
    /// and `tr` parameters are not, nor is a parameter named twice or
    /// `req` on a status, which only a response has.
    #[must_use]
    pub fn from_identifier(item: &Item) -> Option<Self> {
        let Bare::String(name) = &item.bare else {
            return None;
        };
        let mut key = None;
        let mut bytes = false;
        let mut requested = false;
        for (parameter, value) in &item.parameters {
            match (parameter.as_str(), value) {
                (KEY, Bare::String(member)) if key.is_none() => key = Some(member.clone()),
                (BYTES, Bare::Boolean(true)) if !bytes => bytes = true,
                (REQUEST, Bare::Boolean(true)) if !requested => requested = true,
                _ => return None,
            }
        }
        let part = match (Self::named(name)?, key, bytes) {
            (Self::Field(field), Some(key), false) => Self::Member { field, key },
            (Self::Field(field), None, true) => Self::Bytes(field),
            (part, None, false) => part,
            _ => return None,
        };
        match (part, requested) {
            (Self::Status, true) => None,
            (part, true) => Some(part.of_request()),
            (part, false) => Some(part),
        }
    }

    /// The part named `name`: a derived component, or a field by a name
    /// that is a lower-case token.
    fn named(name: &str) -> Option<Self> {
        if name.starts_with('@') {
            return Self::DERIVED
                .into_iter()
                .find(|component| component.name() == name);
        }
        let field = !name.is_empty()
            && name.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || b"!#$%&'*+-.^_`|~".contains(&byte)
            });
        field.then(|| Self::Field(name.to_owned()))
    }

    /// Its value in `message`, as a signature's base holds it: what
    /// follows its identifier and `: ` on its line.
    ///
    /// The value of a field may be a credential, an `Authorization` among
    /// them, so it is a secret where a line of the field is one.
    ///
    /// # Errors
    ///
    /// The message lacks the part, its target cannot be read, a field asked
    /// for by key is no dictionary, or a value holds a line break.
    pub fn value(&self, message: &Message<'_>) -> Result<SecretText, BaseError> {
        let missing = || BaseError::Missing {
            component: self.name().to_owned(),
        };
        let value = match (self, message) {
            (Self::Request(part), Message::Response { request, .. }) => {
                let request = request.as_ref().ok_or_else(missing)?;
                return part.value(&Message::Request(*request));
            }
            (Self::Status, Message::Response { status, .. }) => {
                SecretText::plain(status.to_string())
            }
            (Self::Request(_) | Self::Status, Message::Request(_)) => return Err(missing()),
            (Self::Field(name), message) => {
                combined(message.headers(), name).ok_or_else(missing)?
            }
            (Self::Bytes(name), message) => lines(message.headers(), name).ok_or_else(missing)?,
            (Self::Member { field, key }, message) => {
                let joined = combined(message.headers(), field).ok_or_else(missing)?;
                let dictionary =
                    parse_dictionary(&joined.expose()).map_err(|_| BaseError::NotADictionary {
                        component: field.clone(),
                    })?;
                let (_, member) = dictionary
                    .into_iter()
                    .find(|(held, _)| held == key)
                    .ok_or_else(missing)?;
                // A member read from a field writes again as it was read.
                kept(
                    member.write().ok().ok_or_else(missing)?,
                    joined.holds_secret(),
                )
            }
            (derived, Message::Request(request)) => SecretText::plain(derived.derived(request)?),
            (_, Message::Response { .. }) => return Err(missing()),
        };
        if value.expose().contains(['\r', '\n']) {
            return Err(BaseError::Broken {
                component: self.name().to_owned(),
            });
        }
        Ok(value)
    }

    /// The value of a component a request's method and target hold.
    fn derived(&self, request: &Request<'_>) -> Result<String, BaseError> {
        if *self == Self::Method {
            return Ok(request.method.to_owned());
        }
        let target = Target::read(request.target).ok_or(BaseError::Target)?;
        Ok(match self {
            Self::TargetUri => target.uri(),
            Self::Authority => target.authority,
            Self::Scheme => target.scheme,
            Self::Path => target.path.to_owned(),
            _ => format!("?{}", target.query.unwrap_or_default()),
        })
    }
}

/// The value of the field `name` in `headers` as a signature covers it
/// (RFC 9421, section 2.1): every line of it, each with the space around it
/// trimmed and any obsolete line folding within it made one space, joined
/// by `, `; nothing where the field was not sent.
///
/// A message's `Content-Digest` or `ETag` is read so for what a signature
/// covers of it. The value is a secret where a line of the field is one.
///
/// ```
/// use lunarlight_http::Headers;
/// use lunarlight_signature::message::combined;
///
/// let headers = Headers::received([("Cache-Control", "max-age=60"), ("cache-control", " no-store ")]);
/// let value = combined(&headers, "cache-control").expect("it was sent");
/// assert_eq!(value.expose().as_str(), "max-age=60, no-store");
/// assert!(combined(&headers, "etag").is_none());
/// ```
#[must_use]
pub fn combined(headers: &Headers, name: &str) -> Option<SecretText> {
    let mut secret = false;
    let values: Vec<String> = headers
        .all(name)
        .map(|value| {
            secret |= value.holds_secret();
            unfolded(value.expose().trim_matches([' ', '\t']))
        })
        .collect();
    (!values.is_empty()).then(|| kept(values.join(", "), secret))
}

/// `value` as a secret where what it was made of held one.
fn kept(value: String, secret: bool) -> SecretText {
    if secret {
        SecretText::secret(Secret::new(value))
    } else {
        SecretText::plain(value)
    }
}

/// `value` with each line break that space follows, and the space around
/// it, made one space, as RFC 9112 reads an obsolete line folding. From the
/// first line break that is not one on, the value is kept as it is, and
/// refused later: it would forge a line of the base.
fn unfolded(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find(['\r', '\n']) {
        let (before, after) = rest.split_at(at);
        let Some(next) = after
            .strip_prefix("\r\n")
            .or_else(|| after.strip_prefix('\n'))
        else {
            break;
        };
        let folded = next.trim_start_matches([' ', '\t']);
        if folded.len() == next.len() {
            break;
        }
        out.push_str(before.trim_end_matches([' ', '\t']));
        out.push(' ');
        rest = folded;
    }
    out.push_str(rest);
    out
}

/// Every line of the field `name` in `headers`, trimmed and written as a
/// byte sequence, joined by `, `; nothing where the field was not sent. A
/// secret where a line of the field is one.
fn lines(headers: &Headers, name: &str) -> Option<SecretText> {
    let mut secret = false;
    let values: Vec<String> = headers
        .all(name)
        .map(|value| {
            secret |= value.holds_secret();
            let line = value.expose();
            let bytes = line.trim_matches([' ', '\t']).as_bytes().to_vec();
            Bare::Bytes(bytes).write().unwrap_or_default()
        })
        .collect();
    (!values.is_empty()).then(|| kept(values.join(", "), secret))
}

#[cfg(test)]
mod tests;
