//! Why an archive was not unpacked, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::UnpackError;

/// What it means where the archive holds what is not unpacked.
const NOTHING: &str = "Nothing of it was unpacked: an archive lands whole, or not at all.";

/// An archive that is not read, a name that is not taken and a file that is
/// refused are each explained as the crate that refused it explains it. The
/// detail names the entry.
impl Explain for UnpackError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Gzip(error) => return error.explain(code),
            Self::Archive(error) => return error.explain(code),
            Self::Files(error) => return error.explain(code),
            Self::Name { error, .. } => {
                return error.explain(code).with_detail(&self.to_string());
            }
            Self::Other { .. } => (
                "An entry of the archive is neither a file nor a directory.",
                "Make the archive of files and directories alone, or ask for its other entries to be passed over.",
            ),
            Self::NoText { .. } => (
                "A path of the archive is no text.",
                "Make the archive with each name in UTF-8.",
            ),
            Self::Taken(_) => (
                "Something stands where a file of the archive was to be made.",
                "Move it out of the way, or unpack the archive into an empty directory.",
            ),
        };
        Problem::new(code, what, NOTHING, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_files::{Below, FilesError, FilesErrorKind};
    use lunarlight_tar::EntryKind;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNPACK = "ACME-7" { status: 422, title: "Not unpacked", docs: "Make the archive again." }
    }

    #[test]
    fn what_the_archive_holds_is_explained_with_its_entry_in_the_detail() {
        for (error, what, todo) in [
            (
                UnpackError::Other {
                    path: "a/link".to_owned(),
                    kind: EntryKind::SymbolicLink,
                },
                "An entry of the archive is neither a file nor a directory.",
                "Make the archive of files",
            ),
            (
                UnpackError::NoText {
                    path: "a/\u{fffd}".to_owned(),
                },
                "A path of the archive is no text.",
                "Make the archive with each name",
            ),
            (
                UnpackError::Taken(Below::new("a/b").unwrap()),
                "Something stands where a file of the archive was to be made.",
                "Move it out of the way",
            ),
        ] {
            let problem = error.explain(UNPACK);
            assert_eq!(problem.code(), UNPACK);
            assert_eq!((problem.what(), problem.means()), (what, NOTHING));
            assert!(problem.todo().starts_with(todo), "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn a_refusal_of_another_crate_is_explained_as_that_crate_explains_it() {
        let gzip = lunarlight_gzip::read(b"no gzip", lunarlight_gzip::Limits::new()).unwrap_err();
        let tar = lunarlight_tar::read(b"no tar", lunarlight_tar::Limits::new()).unwrap_err();
        assert_eq!(
            UnpackError::Gzip(gzip).explain(UNPACK),
            gzip.explain(UNPACK)
        );
        assert_eq!(
            UnpackError::Archive(tar).explain(UNPACK),
            tar.explain(UNPACK)
        );
        let path = Below::new("a/b").unwrap();
        let refused = FilesError::new(FilesErrorKind::Refused, &path, "denied");
        assert_eq!(
            UnpackError::Files(refused.clone()).explain(UNPACK),
            refused.explain(UNPACK)
        );
        let error = Below::new("../up").unwrap_err();
        let named = UnpackError::Name {
            path: "../up".to_owned(),
            error,
        };
        let problem = named.explain(UNPACK);
        assert_eq!(problem.what(), error.explain(UNPACK).what());
        assert_eq!(problem.detail(), Some(named.to_string().as_str()));
    }
}
