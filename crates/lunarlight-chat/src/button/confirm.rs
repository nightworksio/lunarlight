//! The dialog Slack asks a member with before a press of a button is sent
//! in.
//!
//! A press that merges, deletes or deploys is one a member makes by
//! mistake, too. Slack shows a dialog that says what the press will do,
//! and sends the press in only where the member confirms it
//! (<https://docs.slack.dev/reference/block-kit/composition-objects/confirmation-dialog-object/>).

use lunarlight_json::New;

use super::{Style, held, labelled, plain};
use crate::error::Error;

/// The most characters of a dialog's title
/// (<https://docs.slack.dev/reference/block-kit/composition-objects/confirmation-dialog-object/>).
pub const MOST_CONFIRM_TITLE_CHARS: usize = 100;
/// The most characters of what a dialog says (same page).
pub const MOST_CONFIRM_TEXT_CHARS: usize = 300;
/// The most characters of the label of each of a dialog's two buttons
/// (same page).
pub const MOST_CONFIRM_LABEL_CHARS: usize = 30;

/// A dialog a member is asked to confirm a press in, which
/// [`Button::confirm`](crate::Button::confirm) gives an action: its title,
/// what it says, and the labels of the button that sends the press and of
/// the one that does not. All of it is plain text, so nothing in it is
/// read as markup, a mention or a link.
///
/// ```
/// use lunarlight_chat::{Button, Confirm, Style};
///
/// let sure = Confirm::new("Merge it?", "Merges #12 into main.", "Merge", "Cancel")?;
/// let merge = Button::action("Merge", "merge", Style::Primary)?
///     .plain_value("12")?
///     .confirm(sure)?;
/// assert_eq!(merge.carries(), Some("12"));
/// # Ok::<(), lunarlight_chat::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirm {
    title: String,
    text: String,
    yes: String,
    no: String,
}

impl Confirm {
    /// The dialog titled `title` that says `text`, `yes` the label of the
    /// button that sends the press and `no` of the one that does not.
    ///
    /// The title and the labels are each folded onto one line, as a
    /// button's label is, and the text keeps its lines, with no white
    /// space at either end.
    ///
    /// # Errors
    ///
    /// [`BadButton`](crate::Kind::BadButton) where one is empty, or longer
    /// than Slack takes:
    /// [`MOST_CONFIRM_TITLE_CHARS`], [`MOST_CONFIRM_TEXT_CHARS`] and
    /// [`MOST_CONFIRM_LABEL_CHARS`]; one that is too long says how long it
    /// is and how long it may be, as [`sizes`](Error::sizes).
    pub fn new(title: &str, text: &str, yes: &str, no: &str) -> Result<Self, Error> {
        Ok(Self {
            title: labelled(title, MOST_CONFIRM_TITLE_CHARS)?,
            text: held(text.trim().to_owned(), MOST_CONFIRM_TEXT_CHARS)?,
            yes: labelled(yes, MOST_CONFIRM_LABEL_CHARS)?,
            no: labelled(no, MOST_CONFIRM_LABEL_CHARS)?,
        })
    }

    /// Its title, on one line.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// What it says.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The label of the button that sends the press.
    #[must_use]
    pub fn yes(&self) -> &str {
        &self.yes
    }

    /// The label of the button that sends nothing.
    #[must_use]
    pub fn no(&self) -> &str {
        &self.no
    }

    /// Slack's `confirm` object of it, for a button drawn as `style`: the
    /// button that confirms one that destroys is drawn as one that does,
    /// and any other as Slack draws it where it is told nothing.
    pub(super) fn slack(&self, style: Style) -> New<'_> {
        let mut written = vec![
            ("title", plain(&self.title)),
            ("text", plain(&self.text)),
            ("confirm", plain(&self.yes)),
            ("deny", plain(&self.no)),
        ];
        if style == Style::Danger {
            written.push(("style", New::String("danger")));
        }
        New::Object(written)
    }
}

#[cfg(test)]
mod tests;
