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
#[derive(Debug, Clone)]
pub struct Writing {
    marker: String,
    rules: Map<String, Value>,
    secrets: Vec<Secret>,
    known: Vec<usize>,
    replaced: Vec<(String, usize)>,
    handed: Vec<usize>,
    marker_key: Option<usize>,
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
            replaced: Vec::new(),
            handed: Vec::new(),
            marker_key: None,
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

    /// A known value, named `name` where it has one, that `text` replaces and
    /// not the marker. A text that cannot is refused where a redactor is made.
    ///
    /// # Errors
    ///
    /// [`NotText`] where the value is not UTF-8.
    pub fn known_as(
        &mut self,
        value: &[u8],
        name: Option<&str>,
        text: &str,
    ) -> Result<(), NotText> {
        let place = self.lent(value, name)?;
        self.replaced
            .extend(place.map(|place| (text.to_owned(), place)));
        Ok(())
    }

    /// The fewest characters of a known value that is looked for. None is
    /// refused where a redactor is made, as a request that cannot be read.
    pub fn shortest_known(&mut self, shortest: usize) {
        self.rules
            .insert("shortest_known".to_owned(), json!(shortest));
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

    /// The key each marker is drawn from its value with, in place of one
    /// given before: any bytes, the one value the rules name that is no
    /// text. One too short is refused where a redactor is made, an empty one
    /// among them.
    pub fn marker_key(&mut self, key: &[u8]) {
        let key = Secret::new(key, None);
        match self.marker_key.and_then(|at| self.secrets.get_mut(at)) {
            Some(held) => *held = key,
            None => self.marker_key = Some(self.held(key)),
        }
    }

    /// The rules written, with every value they name.
    #[must_use]
    pub fn written(self) -> Written {
        let mut rules = self.rules.clone();
        rules.insert("known".to_owned(), json!(self.known));
        if !self.replaced.is_empty() {
            let replaced = self.replaced.iter();
            let replaced = replaced.map(|(text, place)| json!({ "text": text, "known": [place] }));
            rules.insert("replaced".to_owned(), replaced.collect());
        }
        rules.insert("handed".to_owned(), json!(self.handed));
        if let Some(place) = self.marker_key {
            rules.insert("marker_key".to_owned(), json!(place));
        }
        Written {
            rules: Value::Object(rules).to_string(),
            writing: self,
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
    writing: Writing,
    rules: String,
}

impl Written {
    /// The rules of everything that ships, writing [`MARKER`].
    #[must_use]
    pub fn shipped() -> Self {
        Writing::new(MARKER, false).written()
    }

    /// The same rules, each marker drawn from its value with `key`, as
    /// [`Writing::marker_key`] says.
    #[must_use]
    pub fn with_marker_key(&self, key: &[u8]) -> Self {
        let mut writing = self.writing.clone();
        writing.marker_key(key);
        writing.written()
    }

    /// What a redactor of them writes in place of what it removes.
    #[must_use]
    pub fn marker(&self) -> &str {
        &self.writing.marker
    }

    /// The rules as [`Redactor::new`](super::Redactor::new) reads them.
    #[must_use]
    pub fn rules(&self) -> &str {
        &self.rules
    }

    /// Each value they name, in its place.
    #[must_use]
    pub fn secrets(&self) -> Vec<&Secret> {
        self.writing.secrets.iter().collect()
    }

    /// How many known values they hold, those with a text of their own too.
    #[must_use]
    pub const fn known(&self) -> usize {
        self.writing
            .known
            .len()
            .saturating_add(self.writing.replaced.len())
    }

    /// How many values handed they hold.
    #[must_use]
    pub const fn handed(&self) -> usize {
        self.writing.handed.len()
    }
}

#[cfg(test)]
mod tests;
