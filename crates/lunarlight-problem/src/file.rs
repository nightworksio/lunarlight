//! What a reader says about a file it did not read, or did not change.
//!
//! A file a person keeps, JSON, XML or Markdown, is refused in the same few
//! ways: it is not whole, it is larger than the application takes, or the
//! change asked of it cannot be made. Someone who meets one of these meets
//! it from more than one reader, and reads the same sentence from each.

/// What it means that a file is not written in its language: none of it
/// is used, so nothing half-read goes on from there.
pub const UNREAD: &str = "Nothing in the file was read.";

/// What it means that a change to a file was not made: it is all or
/// nothing, so the file is as it was.
pub const UNCHANGED: &str = "The file was left as it was.";

/// What to do about a file that is not whole. The error names the line, and
/// a file cut short on its way is the most common cause.
pub const REPAIR: &str = "Check the file at that line, or ask for a copy that is whole.";

/// What to do about a file larger than the application takes. A file that
/// large is often not the one meant, and one that is can be split.
pub const SPLIT: &str = "Check that it is the file you meant, and split it if it is.";

/// What a reader's limits hold a file to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// The file as it is read.
    Read,
    /// The file as it is read, and as a change would make it: a change that
    /// would make a file the reader refuses is refused instead.
    ReadAndWritten,
}

/// What it means that a file passes a limit, said of what the limits hold.
#[must_use]
pub const fn larger(held: Held) -> &'static str {
    match held {
        Held::Read => "The file is larger in one place than this application reads.",
        Held::ReadAndWritten => {
            "The file is larger in one place than this application reads or writes."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_explained_in_these_words() {
        assert_eq!(UNREAD, "Nothing in the file was read.");
        assert_eq!(UNCHANGED, "The file was left as it was.");
        assert_eq!(
            REPAIR,
            "Check the file at that line, or ask for a copy that is whole."
        );
        assert_eq!(
            SPLIT,
            "Check that it is the file you meant, and split it if it is."
        );
        assert_eq!(
            larger(Held::Read),
            "The file is larger in one place than this application reads."
        );
        assert_eq!(
            larger(Held::ReadAndWritten),
            "The file is larger in one place than this application reads or writes."
        );
    }
}
