//! The errors of files below a directory, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, FilesError, FilesErrorKind, LinkError, LinkErrorKind, ObjectsError};
#[cfg(feature = "grants")]
use crate::{GrantError, UploadError};

impl Explain for FilesError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            FilesErrorKind::Escaped => (
                "A link, or something that is not a plain file, stands where a file was expected.",
                "Nothing was read or written through it.",
                "Look at who put it there, take it away, and try again.",
            ),
            FilesErrorKind::TooLarge => (
                "The file is larger than the program reads.",
                "Nothing of it was used.",
                "Check that it is the file the program expects, or make it smaller.",
            ),
            FilesErrorKind::TooDeep => (
                "A directory lies deeper than the listing goes.",
                "Nothing below it was listed.",
                "Check that it is the directory the program expects, or list it deeper.",
            ),
            FilesErrorKind::BadCursor => (
                "The cursor is not one this listing gave.",
                "Nothing was listed by it.",
                "Go on after a cursor as it was answered, or start the listing again.",
            ),
            FilesErrorKind::Expired => (
                "What the listing was read at is gone.",
                "Nothing was listed by the cursor.",
                "Start the listing again.",
            ),
            FilesErrorKind::NotOwned => (
                "A directory on the way belongs to another user.",
                "Nothing was written there.",
                "Give the directory to the user the program runs as, or keep its files elsewhere.",
            ),
            FilesErrorKind::Absent => (
                "A directory the file belongs in is not there.",
                "Nothing was written.",
                "Make the directory, or point the program at the one it should use.",
            ),
            // The platform's words below say which.
            FilesErrorKind::Refused => (
                "The system refused to read or write the file.",
                "The file is as it was.",
                "Read why below: a permission, a full disk or a directory in the way.",
            ),
            FilesErrorKind::Unsupported => (
                "The place the files are kept cannot do this in one step.",
                "Nothing was changed.",
                "Keep these files where it can be done, such as a directory of a disk.",
            ),
            FilesErrorKind::Changed => (
                "The file was changed or replaced while it was being read.",
                "What was read is the start of the old file, and nothing of the new one was.",
                "Read it again from its start.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

/// A store's refusal is explained as the refusal of a file is: the store
/// stands where the file system would.
impl Explain for ObjectsError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            FilesErrorKind::TooLarge => (
                "The object is larger than the program reads.",
                "Nothing of it was used.",
                "Check that it is the object the program expects, or make it smaller.",
            ),
            FilesErrorKind::Unsupported => (
                "The store cannot do this in one step.",
                "Nothing was changed.",
                "Keep these objects in a store that can.",
            ),
            FilesErrorKind::Changed => (
                "The object was replaced or taken away while it was being read.",
                "What was read is the start of the old object, and nothing of the new one was.",
                "Read it again from its start.",
            ),
            _ => (
                "The store refused to read or write the object.",
                "The object is as it was.",
                "Read why below: a permission, a bucket that is not there or a store that could not be reached.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

impl Explain for LinkError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self.reason() {
            LinkErrorKind::Lifetime => (
                "A link is asked to hold for a time no link does.",
                "Ask for one that holds for at least a second and at most seven days.",
            ),
            LinkErrorKind::Path => (
                "The file is named in a way a link cannot carry.",
                "Name the file by a shorter path, without `${` in it.",
            ),
            LinkErrorKind::MediaType => (
                "The media type an upload is held to is not one.",
                "Name one as a Content-Type writes it, such as image/png.",
            ),
            LinkErrorKind::Refused => (
                "The link to the file cannot be signed.",
                "Read why below: the store's address, or the hosts its key is bound to.",
            ),
        };
        Problem::new(code, what, "No link was made.", todo).with_detail(&self.to_string())
    }
}

/// A key is the program's to put right. Every other is what a client sent,
/// and is told to it as one thing: which it was is in the detail, for the
/// program's own log.
#[cfg(feature = "grants")]
impl Explain for GrantError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Key => (
                "The key that signs the links to files is too short.",
                "No link is made or taken.",
                "Set a key of at least 32 random bytes.",
            ),
            _ => (
                "The link does not open this file.",
                "Nothing was read or written.",
                "Ask for a new link, and use it as it is before it expires.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(feature = "grants")]
impl Explain for UploadError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The upload is not what its link was made for.",
            "Nothing was written.",
            "Send the file the link was asked for, as the media type it was asked for.",
        )
        .with_detail(&self.to_string())
    }
}

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A path does not name a file below its directory.",
            "Nothing was read or written.",
            "Name the file by a relative path, parted by `/`, with no `..` in it.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Below;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FILES = "ACME-1" { status: 500, title: "No file", docs: "Check the file." }
    }

    #[test]
    fn each_reason_says_what_became_of_the_file() {
        let path = Below::new("kept.json").unwrap();
        for (reason, what) in [
            (FilesErrorKind::Escaped, "A link"),
            (FilesErrorKind::TooLarge, "larger than"),
            (FilesErrorKind::TooDeep, "deeper than the listing goes"),
            (FilesErrorKind::BadCursor, "not one this listing gave"),
            (FilesErrorKind::Expired, "was read at is gone"),
            (FilesErrorKind::NotOwned, "another user"),
            (FilesErrorKind::Absent, "is not there"),
            (FilesErrorKind::Refused, "The system refused"),
            (FilesErrorKind::Unsupported, "cannot do this in one step"),
            (FilesErrorKind::Changed, "while it was being read"),
        ] {
            let error = FilesError::new(reason, &path, "said");
            let problem = error.explain(FILES);
            assert_eq!(problem.code(), FILES);
            assert!(problem.what().contains(what), "{}", problem.what());
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn a_store_s_refusal_says_what_became_of_the_object() {
        let refused = ObjectsError::refused("S3 answered 403");
        let problem = refused.explain(FILES);
        assert_eq!(problem.code(), FILES);
        assert_eq!(
            problem.what(),
            "The store refused to read or write the object."
        );
        assert_eq!(problem.detail(), Some(refused.to_string().as_str()));
        let large = ObjectsError::too_large(1).explain(FILES);
        assert_eq!(large.what(), "The object is larger than the program reads.");
        let unsupported = ObjectsError::unsupported("no conditional put").explain(FILES);
        assert_eq!(unsupported.what(), "The store cannot do this in one step.");
        assert_eq!(unsupported.means(), "Nothing was changed.");
        let changed = ObjectsError::new(FilesErrorKind::Changed, "").explain(FILES);
        assert!(changed.what().contains("while it was being read"));
    }

    #[test]
    fn a_link_not_made_says_what_to_ask_for() {
        for (reason, what, todo) in [
            (LinkErrorKind::Lifetime, "a time no link does", "seven days"),
            (LinkErrorKind::Path, "cannot carry", "shorter path"),
            (LinkErrorKind::MediaType, "is not one", "image/png"),
            (LinkErrorKind::Refused, "cannot be signed", "why below"),
        ] {
            let error = LinkError::new(reason, "said");
            let problem = error.explain(FILES);
            assert_eq!(problem.code(), FILES);
            assert!(problem.what().contains(what), "{}", problem.what());
            assert_eq!(problem.means(), "No link was made.");
            assert!(problem.todo().contains(todo), "{}", problem.todo());
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[cfg(feature = "grants")]
    #[test]
    fn a_grant_not_taken_is_one_thing_to_a_client_and_a_key_the_program_s() {
        let key = GrantError::Key.explain(FILES);
        assert_eq!(key.means(), "No link is made or taken.");
        for refused in [GrantError::Forged, GrantError::Expired, GrantError::Path] {
            let problem = refused.explain(FILES);
            assert_eq!(problem.code(), FILES);
            assert_eq!(problem.what(), "The link does not open this file.");
            assert_eq!(problem.detail(), Some(refused.to_string().as_str()));
        }
        let upload = UploadError::Checksum.explain(FILES);
        assert_eq!(upload.code(), FILES);
        assert_eq!(upload.means(), "Nothing was written.");
        assert_eq!(
            upload.detail(),
            Some(UploadError::Checksum.to_string().as_str())
        );
    }

    #[test]
    fn a_refused_path_says_how_to_name_one() {
        let problem = Error::Empty.explain(FILES);
        assert_eq!(
            problem.what(),
            "A path does not name a file below its directory."
        );
        assert_eq!(problem.detail(), Some(Error::Empty.to_string().as_str()));
    }
}
