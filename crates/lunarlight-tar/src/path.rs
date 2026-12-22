//! The path an entry names, held below the directory it is unpacked into.

use crate::{Kind, Limits};

/// The path `raw` names, its segments joined by `/`, the empty ones and
/// each `.` passed over; nothing where it names the directory itself, as
/// `.` and `./` do.
///
/// It is held to `lunarlight_glob::stays_below`, the rule every path read
/// below a directory is held to, so what is answered here is taken by
/// whatever joins it to one.
///
/// The path that is answered is held to the rule as well as the one that
/// was written: `./C:x` is `C:x` once the `.` is passed over, a place on
/// a drive that the written path only hid. So a path answered here is
/// answered as itself when it is read again, and an entry that is made
/// from one is written as an archive that is read.
///
/// # Errors
///
/// The first of [`Kind::PathTooLong`], [`Kind::NotText`], [`Kind::Nul`],
/// [`Kind::Absolute`], [`Kind::Backslash`], [`Kind::Parent`],
/// [`Kind::TooDeep`] and [`Kind::EmptyPath`] that `raw` breaks, in that
/// order.
pub(crate) fn read(raw: &[u8], limits: Limits) -> Result<Option<String>, Kind> {
    let most = limits.most_path_bytes();
    if raw.len() > most {
        return Err(Kind::PathTooLong { most });
    }
    let text = str::from_utf8(raw).map_err(|_| Kind::NotText)?;
    if text.contains('\0') {
        return Err(Kind::Nul);
    }
    below(text)?;
    let segments: Vec<&str> = text
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect();
    let joined = segments.join("/");
    below(&joined)?;
    let most = limits.most_depth();
    if segments.len() > most {
        return Err(Kind::TooDeep { most });
    }
    if text.is_empty() {
        return Err(Kind::EmptyPath);
    }
    Ok(Some(joined).filter(|path| !path.is_empty()))
}

/// Holds `path` to the rule of paths, by the kind an archive that breaks
/// it is refused by.
fn below(path: &str) -> Result<(), Kind> {
    lunarlight_glob::stays_below(path).map_err(|leaves| match leaves {
        lunarlight_glob::Error::Absolute => Kind::Absolute,
        lunarlight_glob::Error::Backslash => Kind::Backslash,
        _ => Kind::Parent,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(raw: &[u8]) -> Result<Option<String>, Kind> {
        read(raw, Limits::new())
    }

    #[test]
    fn a_path_is_its_segments_joined_and_the_directory_itself_is_none() {
        let cases: [(&[u8], Option<&str>); 9] = [
            (b"a", Some("a")),
            (b"a/b.txt", Some("a/b.txt")),
            (b"./a//b/./c/", Some("a/b/c")),
            (b"a/..b/c..", Some("a/..b/c..")),
            (b".hidden/...", Some(".hidden/...")),
            ("caf\u{e9}/\u{65e5}".as_bytes(), Some("caf\u{e9}/\u{65e5}")),
            (b".", None),
            (b"./", None),
            (b"././/", None),
        ];
        for (raw, path) in cases {
            assert_eq!(named(raw), Ok(path.map(str::to_owned)), "{raw:?}");
        }
    }

    #[test]
    fn a_path_that_leaves_or_names_nothing_is_refused_by_its_kind() {
        let cases: [(&[u8], Kind); 14] = [
            (b"", Kind::EmptyPath),
            (b"/etc/passwd", Kind::Absolute),
            (b"\\etc", Kind::Absolute),
            (b"C:\\Windows", Kind::Absolute),
            (b"c:relative", Kind::Absolute),
            (b"a\\b", Kind::Backslash),
            (b"..", Kind::Parent),
            (b"../a", Kind::Parent),
            (b"a/../b", Kind::Parent),
            (b"a/..", Kind::Parent),
            (b"a\0b", Kind::Nul),
            (b"\0", Kind::Nul),
            (b"a/\xff", Kind::NotText),
            (b"\xc3", Kind::NotText),
        ];
        for (raw, kind) in cases {
            assert_eq!(named(raw), Err(kind), "{raw:?}");
        }
    }

    #[test]
    fn a_drive_that_passing_over_a_dot_leaves_first_is_refused_as_one_written_first() {
        let cases: [&[u8]; 5] = [
            b"./C:/Windows",
            b"./c:x",
            b".//./n:.",
            b"././/C:",
            b"./z:/./a",
        ];
        for raw in cases {
            assert_eq!(named(raw), Err(Kind::Absolute), "{raw:?}");
        }
        // A colon that is no drive's, and a drive's that is not first,
        // are part of a name.
        let kept: [(&[u8], &str); 4] = [
            (b"./ab:c", "ab:c"),
            (b"./a/C:x", "a/C:x"),
            (b"./:c", ":c"),
            (b"./1:x", "1:x"),
        ];
        for (raw, path) in kept {
            assert_eq!(named(raw), Ok(Some(path.to_owned())), "{raw:?}");
        }
        // What is answered is answered as itself when it is read again.
        let again: [&[u8]; 5] = [b"./a//b/./c/", b"a", b"./ab:c", b"./a/C:x", b".hidden/..."];
        for raw in again {
            let path = named(raw).unwrap().unwrap();
            assert_eq!(named(path.as_bytes()), Ok(Some(path)), "{raw:?}");
        }
        // Too deep is said of a path that stays, and a drive before it.
        let flat = Limits::new().depth(1);
        assert_eq!(read(b"./C:/a/b", flat), Err(Kind::Absolute));
    }

    #[test]
    fn the_first_rule_broken_is_the_one_said() {
        let short = Limits::new().path_bytes(3).depth(1);
        // Too long before anything else, and not text before what the text
        // would hold.
        assert_eq!(
            read(b"/\xff\0\\", short),
            Err(Kind::PathTooLong { most: 3 })
        );
        assert_eq!(read(b"/\xff\0", short), Err(Kind::NotText));
        assert_eq!(read(b"/\0\\", short), Err(Kind::Nul));
        assert_eq!(read(b"/\\a", short), Err(Kind::Absolute));
        assert_eq!(read(b"\\..", short), Err(Kind::Absolute));
        assert_eq!(read(b"a\\b", short), Err(Kind::Backslash));
        assert_eq!(read(b"../", short), Err(Kind::Parent));
        assert_eq!(read(b"a/b", short), Err(Kind::TooDeep { most: 1 }));
    }

    #[test]
    fn a_path_is_as_long_and_as_deep_as_its_limits_and_no_more() {
        let limits = Limits::new().path_bytes(5).depth(2);
        assert_eq!(read(b"ab/cd", limits), Ok(Some("ab/cd".to_owned())));
        assert_eq!(read(b"a/b", limits), Ok(Some("a/b".to_owned())));
        assert_eq!(read(b"ab/cde", limits), Err(Kind::PathTooLong { most: 5 }));
        assert_eq!(read(b"a/b/c", limits), Err(Kind::TooDeep { most: 2 }));
        // The length is that of the path as written, and the depth that of
        // the segments that name something.
        assert_eq!(read(b"./a/b", limits), Ok(Some("a/b".to_owned())));
        assert_eq!(read(b"./a//b", limits), Err(Kind::PathTooLong { most: 5 }));
        let none = Limits::new().path_bytes(0).depth(0);
        assert_eq!(read(b"", none), Err(Kind::EmptyPath));
        assert_eq!(read(b"a", none), Err(Kind::PathTooLong { most: 0 }));
        let flat = Limits::new().depth(0);
        assert_eq!(read(b"a", flat), Err(Kind::TooDeep { most: 0 }));
        assert_eq!(read(b".", flat), Ok(None));
    }
}
