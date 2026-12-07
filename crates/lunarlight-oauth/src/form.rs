//! The parameters of a request, written as
//! `application/x-www-form-urlencoded`.
//!
//! OAuth writes a token request's body and an authorization request's query
//! in this form (RFC 6749, appendix B). It is written here as the URL
//! Standard serialises it, which `URLSearchParams` and every browser
//! follow: ASCII letters, digits and `*-._` as they are, a space as `+`, and
//! every other byte of the UTF-8 as `%XX` in capitals. A server decodes all
//! of these alike, and one spelling for every language lets a vector hold
//! the body itself.

use std::fmt;

use lunarlight_secret::Secret;

use crate::error::{Error, Reason};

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
    /// The form with `name` set to `value`.
    ///
    /// # Errors
    ///
    /// [`Reason::Setting`] where the name is empty, the value is empty, or
    /// the form has a parameter of that name already: OAuth refuses a
    /// request that names one twice (RFC 6749, section 3.2).
    pub(crate) fn add(&mut self, name: &str, value: Value) -> Result<(), Error> {
        if name.is_empty() || value.sent().is_empty() || self.has(name) {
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

    /// The parameters, written.
    pub(crate) fn written(&self) -> String {
        let mut serializer = form_urlencoded::Serializer::new(String::new());
        for (name, value) in &self.0 {
            serializer.append_pair(name, value.sent());
        }
        serializer.finish()
    }
}

/// `text` written as one value of the form.
pub(crate) fn encoded(text: &str) -> String {
    form_urlencoded::byte_serialize(text.as_bytes()).collect()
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
        assert_eq!(form.written(), "a=b+c&d=e%26f%3D*-._%7E%2F%C3%A9&s=x%2By");
        assert_eq!(encoded("s6Bh:dR k"), "s6Bh%3AdR+k");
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
        assert_eq!(form.written(), "a=b&a=c");
        let mut other = Form::default();
        other.plain("a", "d").unwrap();
        assert_eq!(form.clone().then(&other), Err(Error::new(Reason::Setting)));
        let mut more = Form::default();
        more.plain("f", "g").unwrap();
        more.again("f", "h").unwrap();
        form.then(&more).unwrap();
        assert_eq!(form.written(), "a=b&a=c&f=g&f=h");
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
