//! The errors of files below a directory, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, FilesError, FilesErrorKind, LinkError, LinkErrorKind, ObjectsError, messages};
#[cfg(feature = "grants")]
use crate::{GrantError, UploadError};

impl Explain for FilesError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            FilesErrorKind::Escaped => (
                messages::explained_escaped_what(),
                messages::explained_escaped_means(),
                messages::explained_escaped_todo(),
            ),
            FilesErrorKind::TooLarge => (
                messages::explained_too_large_what(),
                messages::explained_unused(),
                messages::explained_too_large_todo(),
            ),
            FilesErrorKind::TooDeep => (
                messages::explained_too_deep_what(),
                messages::explained_too_deep_means(),
                messages::explained_too_deep_todo(),
            ),
            FilesErrorKind::BadCursor => (
                messages::explained_bad_cursor_what(),
                messages::explained_bad_cursor_means(),
                messages::explained_bad_cursor_todo(),
            ),
            FilesErrorKind::Expired => (
                messages::explained_expired_what(),
                messages::explained_expired_means(),
                messages::explained_expired_todo(),
            ),
            FilesErrorKind::NotOwned => (
                messages::explained_not_owned_what(),
                messages::explained_not_owned_means(),
                messages::explained_not_owned_todo(),
            ),
            FilesErrorKind::Absent => (
                messages::explained_absent_what(),
                messages::explained_absent_means(),
                messages::explained_absent_todo(),
            ),
            // The platform's words below say which.
            FilesErrorKind::Refused => (
                messages::explained_refused_what(),
                messages::explained_refused_means(),
                messages::explained_refused_todo(),
            ),
            FilesErrorKind::Unsupported => (
                messages::explained_unsupported_what(),
                messages::explained_unchanged(),
                messages::explained_unsupported_todo(),
            ),
            FilesErrorKind::Changed => (
                messages::explained_changed_what(),
                messages::explained_changed_means(),
                messages::explained_changed_todo(),
            ),
            FilesErrorKind::Unavailable => (
                messages::explained_unavailable_what(),
                messages::explained_unavailable_means(),
                messages::explained_unavailable_todo(),
            ),
            FilesErrorKind::Unflushed => (
                messages::explained_unflushed_what(),
                messages::explained_unflushed_means(),
                messages::explained_unflushed_todo(),
            ),
            FilesErrorKind::Partial => (
                messages::explained_partial_what(),
                messages::explained_partial_means(),
                messages::explained_partial_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

/// A store's refusal is explained as the refusal of a file is: the store
/// stands where the file system would.
impl Explain for ObjectsError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            FilesErrorKind::TooLarge => (
                messages::explained_object_too_large_what(),
                messages::explained_unused(),
                messages::explained_object_too_large_todo(),
            ),
            FilesErrorKind::Unsupported => (
                messages::explained_object_unsupported_what(),
                messages::explained_unchanged(),
                messages::explained_object_unsupported_todo(),
            ),
            FilesErrorKind::Changed => (
                messages::explained_object_changed_what(),
                messages::explained_object_changed_means(),
                messages::explained_changed_todo(),
            ),
            FilesErrorKind::Unavailable => (
                messages::explained_unavailable_what(),
                messages::explained_unavailable_means(),
                messages::explained_unavailable_todo(),
            ),
            _ => (
                messages::explained_object_refused_what(),
                messages::explained_object_refused_means(),
                messages::explained_object_refused_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

impl Explain for LinkError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self.reason() {
            LinkErrorKind::Lifetime => (
                messages::explained_link_lifetime_what(),
                messages::explained_link_lifetime_todo(),
            ),
            LinkErrorKind::Path => (
                messages::explained_link_path_what(),
                messages::explained_link_path_todo(),
            ),
            LinkErrorKind::MediaType => (
                messages::explained_link_media_type_what(),
                messages::explained_link_media_type_todo(),
            ),
            LinkErrorKind::Refused => (
                messages::explained_link_refused_what(),
                messages::explained_link_refused_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_link_means(), &todo).detailed(self)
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
                messages::explained_grant_key_what(),
                messages::explained_grant_key_means(),
                messages::explained_grant_key_todo(),
            ),
            _ => (
                messages::explained_grant_other_what(),
                messages::explained_untouched(),
                messages::explained_grant_other_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(feature = "grants")]
impl Explain for UploadError {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_upload_what(),
            &messages::explained_absent_means(),
            &messages::explained_upload_todo(),
        )
        .detailed(self)
    }
}

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_path_what(),
            &messages::explained_untouched(),
            &messages::explained_path_todo(),
        )
        .detailed(self)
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
            (FilesErrorKind::Unavailable, "could not be reached"),
            (FilesErrorKind::Unflushed, "is in its place"),
            (FilesErrorKind::Partial, "stopped half way"),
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
        let unavailable = ObjectsError::unavailable("503").explain(FILES);
        assert!(unavailable.what().contains("could not be reached"));
        assert_eq!(unavailable.todo(), "Ask again in a while.");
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
