//! A dialog that keeps the focus and gives it back.

use crate::attribute::{has, may};
use crate::{Attribute, Plan};

/// What an element is called.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Name {
    /// By the text of the element with this id, which everybody sees.
    By(String),
    /// By this text, which only a screen reader says.
    Text(String),
}

/// A modal dialog, over the browser's own: a `<dialog>` opened with
/// `showModal`.
///
/// That element does most of it. While it is open the rest of the page is
/// inert, so that the focus cannot leave the dialog for it, Escape closes
/// it, it is above everything, and as it closes the focus goes back to what
/// had it. What is left is what the browser cannot know: what the dialog is
/// called, where the focus starts, and where it goes when what opened the
/// dialog is gone.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Dialog {
    id: String,
    name: Name,
    help: Option<String>,
    urgent: bool,
    first: Option<String>,
    back: Plan,
}

impl Dialog {
    /// The dialog whose element has the id `id`, called `name`. As it
    /// closes the focus goes where `back` says: what opened it first.
    #[must_use]
    pub fn new(id: &str, name: Name, back: Plan) -> Self {
        Self {
            id: id.to_owned(),
            name,
            help: None,
            urgent: false,
            first: None,
            back,
        }
    }

    /// Explained by the element `id`, whose text is said as it opens. For a
    /// short text: a long one is read better by going through it.
    #[must_use]
    pub fn help(mut self, id: &str) -> Self {
        self.help = Some(id.to_owned());
        self
    }

    /// Asking about something that cannot wait, as before what cannot be
    /// undone: an `alertdialog`.
    #[must_use]
    pub const fn urgent(mut self) -> Self {
        self.urgent = true;
        self
    }

    /// Starting with the focus on the element `id`. Without it the browser
    /// takes the first that can have it, which is not what a person wants
    /// where that one deletes something, or stands below a long text.
    #[must_use]
    pub fn first(mut self, id: &str) -> Self {
        self.first = Some(id.to_owned());
        self
    }

    /// The attributes of the `<dialog>`. Whether it is modal is not among
    /// them: `showModal` says that itself.
    #[must_use]
    pub fn attributes(&self) -> Vec<Attribute> {
        let (by, text) = match &self.name {
            Name::By(id) => (Some(id.clone()), None),
            Name::Text(text) => (None, Some(text.clone())),
        };
        let role = self.urgent.then(|| "alertdialog".to_owned());
        vec![
            has("id", &self.id),
            may("role", role),
            may("aria-labelledby", by),
            may("aria-label", text),
            may("aria-describedby", self.help.clone()),
        ]
    }

    /// The element the focus goes to once it is open, where the browser is
    /// not left to take the first.
    #[must_use]
    pub fn opened(&self) -> Option<&str> {
        self.first.as_deref()
    }

    /// The element the focus goes to once it is closed, as
    /// [`Plan::settle`] answers it.
    #[must_use]
    pub fn closed(&self, there: &dyn Fn(&str) -> bool) -> Option<&str> {
        self.back.settle(there)
    }
}
