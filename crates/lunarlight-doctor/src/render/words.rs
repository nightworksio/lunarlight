//! The words a renderer says around a report's findings: in English as the
//! crate's catalog has them, or in the language of whoever reads the report.

use lunarlight_said::{Message, Said, Says as _};

/// What puts what a message says into the language of a reader, where it has
/// words for it.
pub(super) type Say<'a> = &'a dyn Fn(&Said<'_>) -> Option<String>;

/// `message` as `say` puts it, and in English where there is no `say` or it
/// has no words for it.
pub(super) fn words(message: &Message<'_>, say: Option<Say<'_>>) -> String {
    say.and_then(|say| say(&message.said()))
        .unwrap_or_else(|| message.english().to_owned())
}

#[cfg(test)]
pub(super) mod testing {
    //! A language the renderers' tests are read in.

    use lunarlight_said::Said;

    /// Each message as its id, but for `means`, which the language has no
    /// words for, and `todo`, whose word breaks its line and is markup.
    pub(crate) fn by_id(said: &Said<'_>) -> Option<String> {
        match said.id() {
            "doctor.field.means" => None,
            "doctor.field.todo" => Some("a\n<b>".to_owned()),
            id => Some(id.to_owned()),
        }
    }
}
