//! A field with its label, its help and its error.

use crate::Attribute;
use crate::attribute::{has, id, may, says};

/// A field a person fills in, and the texts that belong to it.
///
/// Its label is the browser's own `<label>`, which a press on goes to the
/// field and which names it. Its help and its error are tied to it here, so
/// that both are read with the field and not only seen beside it (WCAG 2.2,
/// 1.3.1, 3.3.1 and 3.3.2).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Field {
    id: String,
    helped: bool,
    wrong: bool,
    required: bool,
}

impl Field {
    /// The field whose element has the id `id`.
    #[must_use]
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            helped: false,
            wrong: false,
            required: false,
        }
    }

    /// With a text that helps to fill it in.
    #[must_use]
    pub const fn helped(mut self) -> Self {
        self.helped = true;
        self
    }

    /// With what is wrong with it said, where `wrong` is true. Only once a
    /// person has left the field or sent it: before that it is not wrong but
    /// not done.
    #[must_use]
    pub const fn wrong(mut self, wrong: bool) -> Self {
        self.wrong = wrong;
        self
    }

    /// Not to be left empty.
    #[must_use]
    pub const fn required(mut self) -> Self {
        self.required = true;
        self
    }

    /// The attributes of the `<input>`, `<textarea>` or `<select>` itself.
    /// The error is read before the help, since it is what is new.
    #[must_use]
    pub fn control(&self) -> Vec<Attribute> {
        let texts: Vec<String> = [(self.wrong, "error"), (self.helped, "help")]
            .into_iter()
            .filter(|(there, _)| *there)
            .map(|(_, text)| id(&self.id, text))
            .collect();
        let described = (!texts.is_empty()).then(|| texts.join(" "));
        vec![
            has("id", &self.id),
            may("aria-describedby", described),
            says("aria-invalid", self.wrong),
            may("required", self.required.then(String::new)),
        ]
    }

    /// The attributes of its `<label>`.
    #[must_use]
    pub fn label(&self) -> Vec<Attribute> {
        vec![has("for", &self.id)]
    }

    /// The attributes of the element that holds its help.
    #[must_use]
    pub fn help(&self) -> Vec<Attribute> {
        vec![has("id", &id(&self.id, "help"))]
    }

    /// The attributes of the element that holds what is wrong.
    #[must_use]
    pub fn error(&self) -> Vec<Attribute> {
        vec![has("id", &id(&self.id, "error"))]
    }
}
