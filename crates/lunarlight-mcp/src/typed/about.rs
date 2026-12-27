//! What a tool is listed as.

use crate::server::Hints;

/// What a tool is listed as: its name, what it does in the words an
/// assistant chooses it by, and what it does to the world.
///
/// It is made by what the tool does, [`reads`](Self::reads),
/// [`adds`](Self::adds) or [`destroys`](Self::destroys), so that no tool is
/// listed without it: a client asks a person before it calls a tool that
/// changes something. The protocol calls these hints, and a client that
/// does not trust the server heeds none, so they stand in the place of no
/// check of the tool's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    pub(super) name: String,
    pub(super) title: Option<String>,
    pub(super) description: String,
    pub(super) hints: Hints,
}

impl About {
    /// The tool `name`, which does what `description` says and changes
    /// nothing.
    #[must_use]
    pub fn reads(name: &str, description: &str) -> Self {
        Self::new(name, description, Hints::new().read_only(true))
    }

    /// The tool `name`, which does what `description` says and changes
    /// something, by adding to what is there alone.
    #[must_use]
    pub fn adds(name: &str, description: &str) -> Self {
        Self::changing(name, description, false)
    }

    /// The tool `name`, which does what `description` says and may
    /// overwrite or delete what is there.
    #[must_use]
    pub fn destroys(name: &str, description: &str) -> Self {
        Self::changing(name, description, true)
    }

    /// A tool that changes something, and destroys it where `destructive`.
    fn changing(name: &str, description: &str, destructive: bool) -> Self {
        let hints = Hints::new()
            .read_only(false)
            .destructive(destructive)
            .idempotent(false);
        Self::new(name, description, hints)
    }

    /// A tool that keeps to what the application keeps.
    fn new(name: &str, description: &str, hints: Hints) -> Self {
        Self {
            name: name.to_owned(),
            title: None,
            description: description.to_owned(),
            hints: hints.open_world(false),
        }
    }

    /// The tool's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The same, shown to people as `title`.
    #[must_use]
    pub fn titled(mut self, title: &str) -> Self {
        self.title = Some(title.to_owned());
        self
    }

    /// The same, a second call of which with the same arguments changes
    /// nothing more, so a client may call it again where it was not
    /// answered.
    #[must_use]
    pub const fn repeatable(mut self) -> Self {
        self.hints = self.hints.idempotent(true);
        self
    }

    /// The same, which reaches things the application does not keep, as a
    /// search of the web or a mail to anyone does.
    #[must_use]
    pub const fn reaching_out(mut self) -> Self {
        self.hints = self.hints.open_world(true);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_says_what_it_does_to_the_world() {
        let kept = Hints::new().open_world(false);
        assert_eq!(About::reads("a", "b").hints, kept.read_only(true));
        let changes = kept.read_only(false).idempotent(false);
        assert_eq!(About::adds("a", "b").hints, changes.destructive(false));
        let destroys = About::destroys("a", "b");
        assert_eq!(destroys.hints, changes.destructive(true));
        assert_eq!(
            destroys.repeatable().reaching_out().hints,
            changes.destructive(true).idempotent(true).open_world(true)
        );
    }

    #[test]
    fn a_tool_keeps_its_words() {
        let about = About::reads("forecast", "Says the weather.").titled("Forecast");
        assert_eq!(
            (
                about.name.as_str(),
                about.description.as_str(),
                about.title.as_deref()
            ),
            ("forecast", "Says the weather.", Some("Forecast"))
        );
        assert_eq!(about.name(), "forecast");
        assert_eq!(About::reads("a", "b").title, None);
    }
}
