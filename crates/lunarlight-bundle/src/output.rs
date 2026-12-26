//! The files of an app, written.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use lunarlight_spa::List;

use crate::assemble::{Assembled, FILES, LIST, is_below};
use crate::failed::{Failed, Step};

/// The file that is there while a build writes: the name of each file the
/// builds before it wrote or it writes. No file of an app has its name, as
/// none beside the page begins with a dot.
const UNDERWAY: &str = ".lunarlight-bundle.json";

/// Writes the files of `made` into the directory `out`, in place of those a
/// build before wrote there.
///
/// Only what a build wrote is taken out or written over, by the list it left.
/// A directory that holds anything and no list is somebody's, and so is a
/// file at a name of this build's that no build wrote: each is refused. So is
/// a link below `out`, which leads to files that are not the build's. All of
/// it is looked at before anything is changed.
///
/// A build that is stopped half way leaves [`UNDERWAY`], which names what it
/// may have written, so the next one takes its place as it does a whole
/// one's. The list is written last, so that one that is there names files
/// that are.
///
/// # Errors
///
/// [`Step::Write`].
pub(crate) fn write(out: &Path, made: &Assembled) -> Result<(), Failed> {
    std::fs::create_dir_all(out).map_err(|error| unwritten(out, &error))?;
    let mut own = earlier(out)?;
    own.retain(|name| is_below(name));
    let mut gone = Vec::new();
    for name in &own {
        if there(out, name)? {
            gone.push(name.clone());
        }
    }
    for name in made.files().keys() {
        if !own.contains(name) && there(out, name)? {
            let why = format!(
                "`{}` is there, and no build wrote it",
                out.join(name).display()
            );
            return Err(Failed::at(Step::Write, why));
        }
    }

    let underway = out.join(UNDERWAY);
    own.extend(made.files().keys().cloned());
    let names = serde_json::to_vec(&own).map_err(|error| unwritten(out, &error.into()))?;
    std::fs::write(&underway, names).map_err(|error| unwritten(out, &error))?;
    // The list first, so that none is there that names a file that is not.
    gone.sort_by_key(|name| name != LIST);
    for name in &gone {
        std::fs::remove_file(out.join(name)).map_err(|error| unwritten(out, &error))?;
    }
    let (list, files): (Vec<_>, Vec<_>) = made.files().iter().partition(|(name, _)| *name == LIST);
    for (name, bytes) in files.into_iter().chain(list) {
        let file = out.join(name);
        let directory = file.parent().unwrap_or(out);
        std::fs::create_dir_all(directory).map_err(|error| unwritten(out, &error))?;
        std::fs::write(&file, bytes).map_err(|error| unwritten(out, &error))?;
    }
    std::fs::remove_file(&underway).map_err(|error| unwritten(out, &error))
}

/// That `out` cannot be written, for `error`.
fn unwritten(out: &Path, error: &io::Error) -> Failed {
    let why = format!("`{}` cannot be written: {error}", out.display());
    Failed::at(Step::Write, why)
}

/// The names of the files that builds before this one wrote into `out`, or
/// may have.
fn earlier(out: &Path) -> Result<BTreeSet<String>, Failed> {
    if there(out, UNDERWAY)? {
        let text = std::fs::read(out.join(UNDERWAY)).map_err(|error| unwritten(out, &error))?;
        // One that is cut short was being written as its build was stopped,
        // before that build had changed anything.
        if let Ok(names) = serde_json::from_slice(&text) {
            return Ok(names);
        }
    }
    if there(out, LIST)? {
        let list = out.join(LIST);
        let text = std::fs::read(&list).map_err(|error| unwritten(out, &error))?;
        let before = List::read(&String::from_utf8_lossy(&text)).map_err(|error| {
            let why = format!("`{}` is no list of a build: {error}", list.display());
            Failed::at(Step::Write, why)
        })?;
        let names = before.names().chain([LIST, FILES]);
        return Ok(names.map(str::to_owned).collect());
    }
    for entry in std::fs::read_dir(out).map_err(|error| unwritten(out, &error))? {
        let entry = entry.map_err(|error| unwritten(out, &error))?;
        if entry.file_name() != UNDERWAY {
            let why = format!("`{}` holds files that no build wrote", out.display());
            return Err(Failed::at(Step::Write, why));
        }
    }
    Ok(BTreeSet::new())
}

/// Whether the file `name` is below `out`, by directories and a file that
/// are what they say and no links: what a link leads to is not the build's.
///
/// # Errors
///
/// [`Step::Write`] where something else stands at the name or on the way to
/// it.
fn there(out: &Path, name: &str) -> Result<bool, Failed> {
    let mut at = out.to_owned();
    let mut segments = name.split('/').peekable();
    while let Some(segment) = segments.next() {
        at.push(segment);
        let kind = match at.symlink_metadata() {
            Ok(found) => found.file_type(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(unwritten(out, &error)),
        };
        let (is_so, what) = match segments.peek() {
            None => (kind.is_file(), "file"),
            Some(_) => (kind.is_dir(), "directory"),
        };
        if !is_so {
            let why = format!("`{}` is no {what} that a build made", at.display());
            return Err(Failed::at(Step::Write, why));
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use lunarlight_testkit::Scratch;

    use super::*;
    use crate::assemble::{Parts, assemble};

    fn made(name: &str) -> Assembled {
        assemble(&Parts {
            name: "a".to_owned(),
            module: b"\0asm\x01\0\0\0".to_vec(),
            glue: "'a_bg.wasm'".to_owned(),
            page: "<script src=\"/a.js\"></script>".to_owned(),
            named: BTreeMap::from([(format!("/img/{name}"), b"a".to_vec())]),
            ..Parts::default()
        })
        .unwrap()
    }

    /// Whether each of `names` is a file of `out`.
    fn there_are(out: &Path, names: &[&str]) -> Vec<bool> {
        names.iter().map(|name| out.join(name).is_file()).collect()
    }

    #[test]
    fn a_build_takes_the_place_of_the_one_before_and_of_nothing_else() {
        let scratch = Scratch::new("bundle-output").unwrap();
        let out: PathBuf = scratch.path().join("new/dist");
        write(&out, &made("one.txt")).unwrap();
        for (name, bytes) in made("one.txt").files() {
            assert_eq!(&std::fs::read(out.join(name)).unwrap(), bytes, "{name}");
        }
        scratch.write("new/dist/mine.txt", "mine").unwrap();
        write(&out, &made("two.txt")).unwrap();
        let names = ["img/one.txt", "img/two.txt", "mine.txt", LIST, FILES];
        assert_eq!(there_are(&out, &names), [false, true, true, true, true]);
    }

    #[test]
    fn a_directory_that_is_somebody_s_is_left_as_it_is() {
        let scratch = Scratch::new("bundle-somebody").unwrap();
        scratch.write("mine.txt", "mine").unwrap();
        let failed = write(scratch.path(), &made("a.txt")).unwrap_err();
        assert_eq!(failed.step(), Step::Write);
        assert!(failed.why().ends_with("holds files that no build wrote"));
        assert_eq!(
            there_are(scratch.path(), &["mine.txt", LIST]),
            [true, false]
        );
        scratch.write(LIST, "{}").unwrap();
        let failed = write(scratch.path(), &made("a.txt")).unwrap_err();
        assert!(failed.why().contains("is no list of a build"), "{failed}");
        assert_eq!(there_are(scratch.path(), &["mine.txt", LIST]), [true, true]);
    }

    #[test]
    fn a_file_that_no_build_wrote_is_not_written_over() {
        let scratch = Scratch::new("bundle-over").unwrap();
        let out = scratch.path().join("dist");
        write(&out, &made("one.txt")).unwrap();
        scratch.write("dist/img/two.txt", "mine").unwrap();
        let failed = write(&out, &made("two.txt")).unwrap_err();
        assert!(
            failed
                .why()
                .ends_with("img/two.txt` is there, and no build wrote it"),
            "{failed}"
        );
        // Nothing was changed before it was found.
        assert_eq!(std::fs::read(out.join("img/two.txt")).unwrap(), b"mine");
        let names = ["img/one.txt", LIST, FILES, UNDERWAY];
        assert_eq!(there_are(&out, &names), [true, true, true, false]);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_not_followed_and_nothing_is_changed_for_it() {
        use std::os::unix::fs::symlink;

        for (link, to) in [
            ("img", "elsewhere"),
            ("img/one.txt", "elsewhere/one.txt"),
            (LIST, "elsewhere/list.json"),
            (FILES, "elsewhere/nothing"),
            (UNDERWAY, "elsewhere/one.txt"),
        ] {
            let scratch = Scratch::new("bundle-link").unwrap();
            let out = scratch.path().join("dist");
            write(&out, &made("one.txt")).unwrap();
            let kept = std::fs::read(out.join(LIST)).unwrap();
            scratch.write("elsewhere/list.json", kept).unwrap();
            scratch.write("elsewhere/one.txt", "mine").unwrap();
            let linked = out.join(link);
            if linked.exists() {
                std::fs::rename(&linked, scratch.path().join("aside")).unwrap();
            }
            symlink(scratch.path().join(to), &linked).unwrap();
            let failed = write(&out, &made("one.txt")).unwrap_err();
            assert!(
                failed.why().contains("that a build made"),
                "{link}: {failed}"
            );
            let mine = std::fs::read(scratch.path().join("elsewhere/one.txt"));
            assert_eq!(mine.unwrap(), b"mine", "{link}");
            let nothing = scratch.path().join("elsewhere/nothing");
            assert!(!nothing.exists(), "{link}");
            assert!(linked.symlink_metadata().unwrap().is_symlink(), "{link}");
        }
    }

    #[test]
    fn a_build_that_was_stopped_half_way_is_taken_the_place_of() {
        let whole = |out: &Path| {
            for (name, bytes) in made("two.txt").files() {
                assert_eq!(&std::fs::read(out.join(name)).unwrap(), bytes, "{name}");
            }
            assert_eq!(there_are(out, &["img/one.txt", UNDERWAY]), [false, false]);
        };
        let names = r#"["files.rs","img/one.txt","img/two.txt","index.html","list.json"]"#;
        for (left, underway) in [
            // Stopped as it took out the files before, wrote its own, wrote
            // its list, and was done.
            (&["img/one.txt", "index.html"][..], names),
            (&["img/two.txt"][..], names),
            (&["img/two.txt", LIST][..], names),
            (&[][..], names),
            // Stopped as it said what it would do, in a directory of its own.
            (&[][..], r#"["files.rs","img/o"#),
            (&[][..], ""),
        ] {
            let scratch = Scratch::new("bundle-half").unwrap();
            for name in left {
                scratch.write(format!("dist/{name}"), "ha").unwrap();
            }
            scratch.write(format!("dist/{UNDERWAY}"), underway).unwrap();
            let out = scratch.path().join("dist");
            write(&out, &made("two.txt")).unwrap();
            whole(&out);
        }

        // Stopped as it said so over a whole build, whose list still holds.
        let scratch = Scratch::new("bundle-half-over").unwrap();
        let out = scratch.path().join("dist");
        write(&out, &made("one.txt")).unwrap();
        scratch.write(format!("dist/{UNDERWAY}"), "[").unwrap();
        write(&out, &made("two.txt")).unwrap();
        whole(&out);

        // What it may have written is no word on a file beside it, nor one
        // elsewhere.
        let scratch = Scratch::new("bundle-half-beside").unwrap();
        scratch.write("mine.txt", "mine").unwrap();
        scratch.write("dist/mine.txt", "mine").unwrap();
        let listed = r#"["../mine.txt","img/one.txt"]"#;
        scratch.write(format!("dist/{UNDERWAY}"), listed).unwrap();
        write(&scratch.path().join("dist"), &made("two.txt")).unwrap();
        assert_eq!(
            there_are(scratch.path(), &["mine.txt", "dist/mine.txt"]),
            [true, true]
        );
        // A cut short one beside somebody's file makes it nobody else's.
        let scratch = Scratch::new("bundle-half-somebody").unwrap();
        scratch.write("mine.txt", "mine").unwrap();
        scratch.write(UNDERWAY, "[").unwrap();
        let failed = write(scratch.path(), &made("two.txt")).unwrap_err();
        assert!(failed.why().ends_with("holds files that no build wrote"));
    }

    #[cfg(unix)]
    #[test]
    fn a_build_that_cannot_go_on_leaves_no_list_of_files_that_are_not_there() {
        use std::os::unix::fs::PermissionsExt as _;

        let scratch = Scratch::new("bundle-stopped").unwrap();
        let out = scratch.path().join("dist");
        let held_at = |mode: u32| {
            let mode = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(out.join("img"), mode).unwrap();
        };
        let stopped = || {
            let failed = write(&out, &made("two.txt")).unwrap_err();
            assert!(failed.why().contains("cannot be written"), "{failed}");
            there_are(&out, &[LIST, UNDERWAY])
        };
        write(&out, &made("one.txt")).unwrap();
        // What cannot be looked at is found before anything is changed.
        held_at(0o000);
        assert_eq!(stopped(), [true, false]);
        // A file that cannot be taken out: the list went before it.
        held_at(0o500);
        assert_eq!(stopped(), [false, true]);
        // One that cannot be written: the list comes after it.
        held_at(0o700);
        std::fs::remove_file(out.join("img/one.txt")).unwrap();
        held_at(0o500);
        assert_eq!(stopped(), [false, true]);
        held_at(0o700);
        write(&out, &made("two.txt")).unwrap();
        assert_eq!(
            there_are(&out, &[LIST, UNDERWAY, "img/two.txt"]),
            [true, false, true]
        );
    }

    #[test]
    fn a_list_that_names_a_file_elsewhere_takes_none_of_it_out() {
        let scratch = Scratch::new("bundle-elsewhere").unwrap();
        scratch.write("mine.txt", "mine").unwrap();
        let entry = lunarlight_spa::Entry::of("../mine.txt", b"mine");
        scratch
            .write("dist/list.json", List::new(entry).write())
            .unwrap();
        write(&scratch.path().join("dist"), &made("a.txt")).unwrap();
        assert_eq!(
            there_are(scratch.path(), &["mine.txt", "dist/img/a.txt"]),
            [true, true]
        );
    }
}
