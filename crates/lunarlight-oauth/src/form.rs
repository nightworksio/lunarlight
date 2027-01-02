//! The parameters of a request, written as
//! `application/x-www-form-urlencoded`.
//!
//! OAuth writes a token request's body and an authorization request's query
//! in this form (RFC 6749, appendix B). By default it is written as the URL
//! Standard serialises it, which `URLSearchParams` and every browser
//! follow: ASCII letters, digits and `*-._` as they are, a space as `+`, and
//! every other byte of the UTF-8 as `%XX` in capitals. A token request may
//! be written with RFC 3986's unreserved characters instead, as
//! [`Encoding::Unreserved`] says. A server decodes all of these alike, and
//! one spelling for every language lets a vector hold the body itself.

use std::fmt;

use lunarlight_encoding::percent::{self, Kept};
use lunarlight_secret::{Carried, Secret};

use crate::error::{Error, Reason};

/// How a form's names and values are written: which bytes are kept as
/// they are, and how a space is written.
///
/// A server decodes either alike. Which one a request is written in
/// matters to a caller that holds the bytes it sends to a record, or signs
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Encoding {
    /// As the URL Standard writes a form, and `URLSearchParams` with it:
    /// ASCII letters, digits and `*-._` kept, a space as `+`, and every
    /// other byte as `%XX`, `~` among them.
    #[default]
    Form,
    /// As RFC 3986 writes a part of a URL (section 2.3): its unreserved
    /// characters, ASCII letters, digits and `-._~`, kept, and every other
    /// byte as `%XX`, a space as `%20` and `*` among them.
    Unreserved,
}

impl Encoding {
    /// `text` written as one name or value of a form.
    pub(crate) fn encoded(self, text: &str) -> String {
        match self {
            Self::Form => percent::form(text.as_bytes()),
            Self::Unreserved => percent::encode(text.as_bytes(), Kept::UNRESERVED),
        }
    }
}

/// Whether a request is written with the credentials it carries, to be sent,
/// or with each left empty, to be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Secrets {
    /// Each as it is: a request, which refuses one that is empty.
    Sent,
    /// Each left empty: a preview, which no client sends.
    Emptied,
}

/// A parameter's value: plain, or a credential that is shown nowhere.
#[derive(Clone)]
pub(crate) enum Value {
    /// Text that may be shown.
    Plain(String),
    /// A credential.
    Secret(Secret<String>),
}

impl Value {
    /// The text that is sent.
    fn sent(&self) -> &str {
        match self {
            Self::Plain(text) => text,
            Self::Secret(secret) => secret.expose(),
        }
    }
}

/// Shows a credential as its redaction.
impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plain(text) => fmt::Debug::fmt(text, f),
            Self::Secret(secret) => fmt::Debug::fmt(secret, f),
        }
    }
}

/// Parameters, in the order they are sent, each name once.
#[derive(Debug, Clone, Default)]
pub(crate) struct Form(Vec<(String, Value)>);

impl Form {
    /// A form with no parameters.
    pub(crate) const fn new() -> Self {
        Self(Vec::new())
    }

    /// The form with `name` set to `value`.
    ///
    /// A credential that is empty is taken here, and refused where the form
    /// is written to be sent, as [`with`](Self::with) says: a preview leaves
    /// every credential empty, so it is written whatever one holds.
    ///
    /// # Errors
    ///
    /// [`Reason::Setting`] where the name is empty, a plain value is empty,
    /// or the form has a parameter of that name already: OAuth refuses a
    /// request that names one twice (RFC 6749, section 3.2).
    pub(crate) fn add(&mut self, name: &str, value: Value) -> Result<(), Error> {
        let empty = matches!(&value, Value::Plain(text) if text.is_empty());
        if name.is_empty() || empty || self.has(name) {
            return Err(Error::new(Reason::Setting));
        }
        self.0.push((name.to_owned(), value));
        Ok(())
    }

    /// The form with `name` set to the plain `value`.
    pub(crate) fn plain(&mut self, name: &str, value: &str) -> Result<(), Error> {
        self.add(name, Value::Plain(value.to_owned()))
    }

    /// The form with `name` set to the credential `value`.
    pub(crate) fn secret(&mut self, name: &str, value: &Secret<String>) -> Result<(), Error> {
        self.add(name, Value::Secret(value.clone()))
    }

    /// The form with `name` given again, as a token exchange gives each of
    /// its resources and audiences (RFC 8693, section 2.1).
    pub(crate) fn again(&mut self, name: &str, value: &str) -> Result<(), Error> {
        if value.is_empty() {
            return Err(Error::new(Reason::Setting));
        }
        self.0
            .push((name.to_owned(), Value::Plain(value.to_owned())));
        Ok(())
    }

    /// Whether it has a parameter named `name`.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.0.iter().any(|(named, _)| named == name)
    }

    /// Every parameter of `other` after its own, where none of them names
    /// one it has. A name `other` gives twice, as it gives each of its
    /// resources, it keeps twice.
    pub(crate) fn then(&mut self, other: &Self) -> Result<(), Error> {
        if other.0.iter().any(|(name, _)| self.has(name)) {
            return Err(Error::new(Reason::Setting));
        }
        self.0.extend(other.0.iter().cloned());
        Ok(())
    }

    /// The form's credentials that are bound to hosts, each by its name and
    /// its hosts alone: what the request that carries the form is held to,
    /// since the body it is written into is bytes, which carry no binding.
    pub(crate) fn carried(&self) -> Vec<Carried> {
        let held = self.0.iter().filter_map(|(_, value)| match value {
            Value::Secret(secret) => secret.carried(),
            Value::Plain(_) => None,
        });
        held.collect()
    }

    /// The form as it is written with `secrets`: as it is, to be sent, or
    /// with each credential left empty, to be shown.
    ///
    /// # Errors
    ///
    /// [`Reason::Setting`] where it is to be sent and a credential is empty:
    /// a parameter with no value is no credential at all.
    pub(crate) fn with(&self, secrets: Secrets) -> Result<Self, Error> {
        let parameters = self.0.iter().map(|(name, value)| match (value, secrets) {
            (Value::Secret(secret), Secrets::Sent) if secret.expose().is_empty() => {
                Err(Error::new(Reason::Setting))
            }
            (Value::Secret(_), Secrets::Emptied) => {
                Ok((name.clone(), Value::Secret(Secret::new(String::new()))))
            }
            _ => Ok((name.clone(), value.clone())),
        });
        parameters.collect::<Result<_, _>>().map(Self)
    }

    /// The form with the parameters `order` names first, in its order, and
    /// the rest after them, as [`ordered`] puts them.
    pub(crate) fn ordered(&self, order: &[String]) -> Self {
        Self(ordered(self.0.clone(), order, |(name, _)| name))
    }

    /// The parameters, written in `encoding`.
    pub(crate) fn written(&self, encoding: Encoding) -> String {
        self.0
            .iter()
            .map(|(name, value)| {
                let value = encoding.encoded(value.sent());
                format!("{}={value}", encoding.encoded(name))
            })
            .collect::<Vec<_>>()
            .join("&")
    }
}

/// A form built a parameter at a time, with the first that could not be
/// added: each is taken until one cannot be, and that one is answered
/// where the request is written, whatever was added after it.
#[derive(Debug, Clone)]
pub(crate) struct Added {
    form: Form,
    result: Result<(), Error>,
}

impl Added {
    /// None added.
    pub(crate) const fn new() -> Self {
        Self {
            form: Form::new(),
            result: Ok(()),
        }
    }

    /// It, with `name` set to `value` once, as [`Form::add`] sets it.
    pub(crate) fn add(mut self, name: &str, value: Value) -> Self {
        self.result = self.result.and_then(|()| self.form.add(name, value));
        self
    }

    /// It, with `name` set to the plain `value` once.
    pub(crate) fn plain(self, name: &str, value: &str) -> Self {
        self.add(name, Value::Plain(value.to_owned()))
    }

    /// It, with `name` given again, as [`Form::again`] gives it.
    pub(crate) fn again(mut self, name: &str, value: &str) -> Self {
        self.result = self.result.and_then(|()| self.form.again(name, value));
        self
    }

    /// It, refused for a value given beside it that cannot be sent.
    pub(crate) fn refused(mut self) -> Self {
        self.result = Err(Error::new(Reason::Setting));
        self
    }

    /// The parameters added.
    ///
    /// # Errors
    ///
    /// [`Reason::Setting`] where one could not be added: empty, or named
    /// twice; or where it was refused.
    pub(crate) fn form(&self) -> Result<&Form, Error> {
        self.result.clone()?;
        Ok(&self.form)
    }
}

/// `items` with those whose name `order` gives first, in the order it gives
/// them, and every other after them in the order it had. Each name's items
/// stay in the order they had among themselves, so a parameter given
/// several times is written at its place as it was given; a name `order`
/// gives that no item has is passed over.
pub(crate) fn ordered<T>(mut items: Vec<T>, order: &[String], name: impl Fn(&T) -> &str) -> Vec<T> {
    // The sort is stable: what `order` does not place keeps its order.
    items.sort_by_key(|item| {
        order
            .iter()
            .position(|named| named == name(item))
            .unwrap_or(order.len())
    });
    items
}

/// `order` as an order to write in, where it gives each name once: a name
/// given twice has two places, and is refused.
///
/// # Errors
///
/// [`Reason::Setting`] where it gives a name twice.
pub(crate) fn order(names: &[&str]) -> Result<Vec<String>, Error> {
    for (at, name) in names.iter().enumerate() {
        if names.iter().take(at).any(|seen| seen == name) {
            return Err(Error::new(Reason::Setting));
        }
    }
    Ok(names.iter().map(|name| (*name).to_owned()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_is_written_as_the_url_standard_writes_it() {
        let mut form = Form::default();
        form.plain("a", "b c").unwrap();
        form.plain("d", "e&f=*-._~/é").unwrap();
        form.secret("s", &Secret::new("x+y".to_owned())).unwrap();
        assert_eq!(
            form.written(Encoding::Form),
            "a=b+c&d=e%26f%3D*-._%7E%2F%C3%A9&s=x%2By"
        );
        assert_eq!(Encoding::Form.encoded("s6Bh:dR k"), "s6Bh%3AdR+k");
        assert_eq!(Encoding::default(), Encoding::Form);
    }

    #[test]
    fn a_form_is_written_with_rfc_3986_s_unreserved_characters_where_asked() {
        let mut form = Form::default();
        form.plain("a b", "b c").unwrap();
        form.plain("d", "e&f=*-._~/é+").unwrap();
        assert_eq!(
            form.written(Encoding::Unreserved),
            "a%20b=b%20c&d=e%26f%3D%2A-._~%2F%C3%A9%2B"
        );
    }

    #[test]
    fn a_form_is_written_in_the_order_given_and_the_rest_after() {
        let mut form = Form::default();
        form.plain("a", "1").unwrap();
        form.again("b", "2").unwrap();
        form.plain("c", "3").unwrap();
        form.again("b", "4").unwrap();
        form.plain("d", "5").unwrap();
        let given = order(&["c", "b", "z"]).unwrap();
        assert_eq!(
            form.ordered(&given).written(Encoding::Form),
            "c=3&b=2&b=4&a=1&d=5"
        );
        assert_eq!(
            form.ordered(&[]).written(Encoding::Form),
            form.written(Encoding::Form)
        );
        assert_eq!(order(&["a", "b", "a"]), Err(Error::new(Reason::Setting)));
    }

    #[test]
    fn a_name_is_given_once_and_a_value_is_never_empty() {
        let mut form = Form::default();
        form.plain("a", "b").unwrap();
        for (name, value) in [("a", "c"), ("", "c"), ("e", "")] {
            assert_eq!(
                form.plain(name, value),
                Err(Error::new(Reason::Setting)),
                "{name}={value}"
            );
        }
        form.again("a", "c").unwrap();
        assert_eq!(form.again("a", ""), Err(Error::new(Reason::Setting)));
        assert_eq!(form.written(Encoding::Form), "a=b&a=c");
        let mut other = Form::default();
        other.plain("a", "d").unwrap();
        assert_eq!(form.clone().then(&other), Err(Error::new(Reason::Setting)));
        let mut more = Form::default();
        more.plain("f", "g").unwrap();
        more.again("f", "h").unwrap();
        form.then(&more).unwrap();
        assert_eq!(form.written(Encoding::Form), "a=b&a=c&f=g&f=h");
    }

    #[test]
    fn an_empty_credential_is_refused_where_it_is_sent_and_every_one_emptied_for_a_preview() {
        let mut form = Form::default();
        form.plain("a", "b").unwrap();
        form.secret("s", &Secret::new("x".to_owned())).unwrap();
        form.secret("t", &Secret::new(String::new())).unwrap();
        assert_eq!(
            form.with(Secrets::Sent).err(),
            Some(Error::new(Reason::Setting))
        );
        let shown = form.with(Secrets::Emptied).unwrap();
        assert_eq!(shown.written(Encoding::Form), "a=b&s=&t=");
        let mut full = Form::default();
        full.secret("s", &Secret::new("x y".to_owned())).unwrap();
        let sent = full.with(Secrets::Sent).unwrap();
        assert_eq!(sent.written(Encoding::Form), "s=x+y");
        // A plain value is never emptied, and is refused where it is empty.
        assert_eq!(
            Form::default().plain("a", ""),
            Err(Error::new(Reason::Setting))
        );
    }

    #[test]
    fn a_credential_is_shown_as_its_redaction() {
        let mut form = Form::default();
        form.plain("client_id", "app").unwrap();
        form.secret("client_secret", &Secret::new("hunter2".to_owned()))
            .unwrap();
        let shown = format!("{form:?}");
        assert!(shown.contains("app"), "{shown}");
        assert!(!shown.contains("hunter2"), "{shown}");
    }
}
