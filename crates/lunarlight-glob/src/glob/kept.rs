//! What a path keeps once its empty and `.` segments are passed over, held
//! below its directory as the path that was written is.

use super::{SLASH, drive, stays_below};
use crate::Error;

/// The segments `path` keeps, where it stays below the directory it is
/// read from: the path parted by `/`, its empty and `.` segments passed
/// over, so `./a//b/` keeps `a` and `b`.
///
/// Passing them over can bring a path out that nobody checked: `./C:x`
/// stays below as it is written, and what it keeps, `C:x`, is a place on a
/// drive that the `.` only hid. So the path is held to [`stays_below`] as
/// it is written, and what it keeps is held to it too. What is answered,
/// joined by `/`, is then answered as itself when it is read again, which
/// is what lets a path be kept, sent and read back as the same file.
///
/// A path that names the directory itself, `.` and `./` among them, and an
/// empty one keep no segment, and are answered as none: whether that is
/// the directory, nothing or a mistake is the caller's to say, which has
/// the path as it was written.
///
/// A caller that reads `\` as a separator as well writes each as `/`
/// before it asks, so a root and a `..` behind one are seen as they are.
///
/// # Errors
///
/// The first of [`Error::Absolute`], [`Error::Backslash`] and
/// [`Error::Parent`] that `path` breaks as it is written, in that order,
/// as [`stays_below`] says; and [`Error::Absolute`] where it breaks none
/// and what it keeps starts with a drive.
pub fn kept_below(path: &str) -> Result<Vec<&str>, Error> {
    stays_below(path)?;
    let kept: Vec<&str> = path
        .split(SLASH)
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect();
    // A path as written holds no `..`, no `\` and no `/` first, and what it
    // keeps holds none either. A drive is the one thing a `.` can stand
    // before, and it leaves only where it is first.
    if kept.first().is_some_and(|first| drive(first)) {
        return Err(Error::Absolute);
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_keeps_its_segments_but_the_empty_ones_and_each_dot() {
        let cases: [(&str, &[&str]); 9] = [
            ("a", &["a"]),
            ("a/b.txt", &["a", "b.txt"]),
            ("./a//b/", &["a", "b"]),
            ("./a//b/./c/", &["a", "b", "c"]),
            ("a/./b", &["a", "b"]),
            ("a/..b/c..", &["a", "..b", "c.."]),
            (".hidden/...", &[".hidden", "..."]),
            ("caf\u{e9}/\u{65e5}", &["caf\u{e9}", "\u{65e5}"]),
            ("a/ /b", &["a", " ", "b"]),
        ];
        for (path, kept) in cases {
            assert_eq!(kept_below(path), Ok(kept.to_vec()), "{path}");
        }
    }

    #[test]
    fn a_path_that_names_the_directory_itself_or_nothing_keeps_no_segment() {
        for path in ["", ".", "./", "././/", ".//."] {
            assert_eq!(kept_below(path), Ok(Vec::new()), "{path}");
        }
    }

    #[test]
    fn a_path_that_leaves_as_it_is_written_is_refused_as_it_is_without_being_kept() {
        for (path, left) in [
            ("/etc/passwd", Error::Absolute),
            ("//", Error::Absolute),
            ("\\etc", Error::Absolute),
            ("C:\\Windows", Error::Absolute),
            ("c:relative", Error::Absolute),
            ("a\\b", Error::Backslash),
            ("./a\\b", Error::Backslash),
            ("..", Error::Parent),
            ("../a", Error::Parent),
            ("a/../b", Error::Parent),
            ("a/..", Error::Parent),
            ("./..", Error::Parent),
            ("../a\\b", Error::Backslash),
            // What the path breaks as written is said before the drive it
            // keeps.
            ("./C:\\x", Error::Backslash),
            ("./C:/..", Error::Parent),
        ] {
            assert_eq!(kept_below(path), Err(left), "{path}");
            assert_eq!(stays_below(path), Err(left), "{path}");
        }
    }

    #[test]
    fn a_drive_that_passing_over_a_dot_leaves_first_is_refused_as_one_written_first() {
        for hidden in [
            "./C:/Windows",
            ".//./c:x",
            "./C:x",
            "././/C:",
            "./z:/./a",
            "./A:",
            "./Z:",
            "./a:",
            ".//n:.",
        ] {
            // The written path only hides it.
            assert_eq!(stays_below(hidden), Ok(()), "{hidden}");
            assert_eq!(kept_below(hidden), Err(Error::Absolute), "{hidden}");
        }
    }

    #[test]
    fn a_colon_that_is_no_drive_s_and_a_drive_that_is_not_first_are_kept() {
        let cases: [(&str, &[&str]); 11] = [
            ("./ab:c", &["ab:c"]),
            ("./a/C:x", &["a", "C:x"]),
            ("./:c", &[":c"]),
            ("./1:x", &["1:x"]),
            // The characters either side of the letters are none.
            ("./@:x", &["@:x"]),
            ("./[:x", &["[:x"]),
            ("./`:x", &["`:x"]),
            ("./{:x", &["{:x"]),
            ("./\u{e9}:x", &["\u{e9}:x"]),
            // One letter is a name, and a colon of the next segment its own.
            ("./C", &["C"]),
            ("./C/:", &["C", ":"]),
        ];
        for (path, kept) in cases {
            assert_eq!(kept_below(path), Ok(kept.to_vec()), "{path}");
        }
    }

    #[test]
    fn what_is_answered_joined_is_answered_as_itself() {
        for path in [
            "a",
            "./a//b/./c/",
            "./ab:c",
            "./a/C:x",
            ".hidden/...",
            "./:c",
            "./1:x",
            "a/ /b",
            "",
            "./",
        ] {
            let kept = kept_below(path).unwrap();
            let joined = kept.join("/");
            assert_eq!(stays_below(&joined), Ok(()), "{path}");
            assert_eq!(kept_below(&joined), Ok(kept), "{path}");
        }
    }
}
