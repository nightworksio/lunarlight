//! Where an error is in the text it was found in: its first byte, and the
//! line that byte is on.

use lunarlight_lines::{Ends, Place, split};

/// The line ends a message and a placeholder's text are counted by: `\n`,
/// `\r\n` and a lone `\r`, as the editor a translator writes a message in
/// counts them.
pub(crate) const ENDS: Ends = Ends::All;

/// The line ends a `Plural-Forms` header is counted by: `\n` and `\r\n`,
/// as gettext splits a header into its fields.
pub(crate) const HEADER_ENDS: Ends = Ends::Newline;

/// Where each line of a message after the first starts, so that the line
/// of any of its errors is found without reading the message again.
///
/// A message is read once and may be written many times, and each time
/// may find errors in it, so its lines are counted once, when it is read,
/// and kept with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Starts(Vec<usize>);

impl Starts {
    /// The lines of `text`, as [`ENDS`] ends them.
    pub(crate) fn of(text: &str) -> Self {
        Self(
            split(text, ENDS)
                .skip(1)
                .map(|line| line.whole.start)
                .collect(),
        )
    }

    /// The place `offset` bytes into the text: on the line after every
    /// line end that is wholly before it, as `lunarlight-lines` counts it.
    pub(crate) fn place(&self, offset: usize) -> Place {
        let ended = self.0.partition_point(|start| *start <= offset);
        // A text has fewer lines than `usize::MAX`.
        Place::at(offset, ended.saturating_add(1))
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_lines::line_of;

    use super::*;

    #[test]
    fn a_place_is_on_the_line_lunarlight_lines_counts() {
        let text = "a\nb\r\nc\rd\n";
        let starts = Starts::of(text);
        for offset in 0..=text.len().saturating_add(2) {
            let place = starts.place(offset);
            assert_eq!(place.offset(), offset);
            assert_eq!(place.line(), line_of(text, ENDS, offset), "{offset}");
        }
        assert_eq!(Starts::of("one line"), Starts::default());
        assert_eq!(Starts::default().place(5), Place::at(5, 1));
    }
}
