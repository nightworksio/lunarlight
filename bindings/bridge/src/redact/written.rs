//! Rules a host writes value by value, as it reads them from its own
//! arguments: the marker, the keys and the shapes, and each known value and
//! value handed and the key markers are drawn with, held as a secret the rules name by its place. A host's
//! `Rules` is this, so its glue reads its values and decides nothing.

use serde_json::{Map, Value, json};

use super::MARKER;
use crate::secret::Secret;

/// Rules being written. A value that is empty is left out, as it stands for
/// every place; one that is not UTF-8 is refused, as the engine looks for
/// text, and read lossily it would be looked for as another value and never
/// found, so the credential would stay in every line.
#[derive(Debug)]
pub struct Writing {
    marker: String,
    rules: Map<String, Value>,
    secrets: Vec<Secret>,
    known: Vec<usize>,
    handed: Vec<usize>,
}

/// That a value is not UTF-8, which is all the engine's rules are made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotText;

impl Writing {
    /// Rules writing `marker`, each known value by its name where
    /// `named_known` says, and of every key and shape that ships until they
    /// are given.
    #[must_use]
    pub fn new(marker: &str, named_known: bool) -> Self {
        let mut rules = Map::new();
        rules.insert("marker".to_owned(), json!(marker));
        rules.insert("named_known".to_owned(), json!(named_known));
        Self {
            marker: marker.to_owned(),
            rules,
            secrets: Vec::new(),
            known: Vec::new(),
            handed: Vec::new(),
        }
    }

    /// The keys whose values are removed, as the rules write `keys`.
    pub fn keys(&mut self, keys: Value) {
        self.rules.insert("keys".to_owned(), keys);
    }

    /// The shapes, each as the rules write one, in place of those that
    /// ship.
    pub fn shapes(&mut self, shapes: Vec<Value>) {
        self.rules.insert("shapes".to_owned(), Value::Array(shapes));
    }

    /// The keys under which a secret's name is left.
    pub fn references(&mut self, keys: Value) {
        self.rules.insert("references".to_owned(), keys);
    }

    /// A known value, named `name` where it has one.
    ///
    /// # Errors
    ///
    /// [`NotText`] where it is not UTF-8.
    pub fn known(&mut self, value: &[u8], name: Option<&str>) -> Result<(), NotText> {
        let place = self.lent(value, name)?;
        self.known.extend(place);
        Ok(())
    }

    /// A value the host shows a person on purpose, left where it stands
    /// alone.
    ///
    /// # Errors
    ///
    /// [`NotText`] where it is not UTF-8.
    pub fn handed(&mut self, value: &[u8]) -> Result<(), NotText> {
        let place = self.lent(value, None)?;
        self.handed.extend(place);
        Ok(())
    }

    /// The key each marker is drawn from its value with: any bytes, the one
    /// value the rules name that is no text. One too short is refused where
    /// a redactor is made, an empty one among them.
    pub fn marker_key(&mut self, key: &[u8]) {
        let place = self.held(Secret::new(key, None));
        self.rules.insert("marker_key".to_owned(), json!(place));
    }

    /// The rules written, with every value they name.
    #[must_use]
    pub fn written(mut self) -> Written {
        let (known, handed) = (self.known.len(), self.handed.len());
        self.rules.insert("known".to_owned(), json!(self.known));
        self.rules.insert("handed".to_owned(), json!(self.handed));
        Written {
            marker: self.marker,
            rules: Value::Object(self.rules).to_string(),
            secrets: self.secrets,
            known,
            handed,
        }
    }

    /// The place of `value` among the secrets, none where it is empty.
    fn lent(&mut self, value: &[u8], name: Option<&str>) -> Result<Option<usize>, NotText> {
        if value.is_empty() {
            return Ok(None);
        }
        std::str::from_utf8(value).map_err(|_| NotText)?;
        Ok(Some(self.held(Secret::new(value, name))))
    }

    /// The place of `secret` among the secrets.
    fn held(&mut self, secret: Secret) -> usize {
        let place = self.secrets.len();
        self.secrets.push(secret);
        place
    }
}

/// Rules written, as a redactor and values learned are made of them, and
/// the values they name. Its `Debug` writes the rules, which hold no value,
/// and each secret's redaction.
#[derive(Debug)]
pub struct Written {
    marker: String,
    rules: String,
    secrets: Vec<Secret>,
    known: usize,
    handed: usize,
}

impl Written {
    /// The rules of everything that ships, writing [`MARKER`].
    #[must_use]
    pub fn shipped() -> Self {
        Writing::new(MARKER, false).written()
    }

    /// What a redactor of them writes in place of what it removes.
    #[must_use]
    pub fn marker(&self) -> &str {
        &self.marker
    }

    /// The rules as [`Redactor::new`](super::Redactor::new) reads them.
    #[must_use]
    pub fn rules(&self) -> &str {
        &self.rules
    }

    /// Each value they name, in its place.
    #[must_use]
    pub fn secrets(&self) -> Vec<&Secret> {
        self.secrets.iter().collect()
    }

    /// How many known values they hold.
    #[must_use]
    pub const fn known(&self) -> usize {
        self.known
    }

    /// How many values handed they hold.
    #[must_use]
    pub const fn handed(&self) -> usize {
        self.handed
    }
}

#[cfg(test)]
mod tests;
