use super::*;

/// A directory of this test's own beside the test binary, under a name
/// drawn as the kit draws its suffix: a process's id comes round again on
/// a fresh runner, and would find what an earlier run left.
fn scratch(name: &str) -> PathBuf {
    let binary = std::env::current_exe().unwrap();
    let root = binary
        .parent()
        .unwrap()
        .join(format!("kit-tests-{name}-{:016x}", random()));
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// The suffixes `values` hands out, one a call.
fn suffixes(values: &[u64]) -> impl FnMut() -> u64 + '_ {
    let mut next = values.iter().copied();
    move || next.next().unwrap()
}

#[test]
fn the_kit_is_unpacked_into_a_directory_of_its_own_and_removed_after() {
    let under = scratch("unpacked");
    let kit = Kit::unpack(&under, "{}").unwrap();
    let directory = kit.directory().to_owned();
    assert!(directory.starts_with(&under));
    assert_eq!(
        std::fs::read_to_string(directory.join("tools.json")).unwrap(),
        "{}"
    );
    for (name, text) in SCRIPTS {
        assert_eq!(std::fs::read_to_string(kit.script(name)).unwrap(), text);
    }
    drop(kit);
    assert!(!directory.exists());
    std::fs::remove_dir_all(&under).unwrap();
}

#[cfg(unix)]
#[test]
fn a_directory_or_a_link_at_the_name_is_never_used() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let under = scratch("taken");
    // Another user's directory at the first name, holding a script of
    // theirs, and their link at the second, to a directory they read.
    let planted = under.join("lunarlight-check-1-0");
    std::fs::create_dir_all(planted.join("scripts")).unwrap();
    std::fs::write(planted.join("scripts/fuzz.sh"), "theirs").unwrap();
    let theirs = under.join("theirs");
    std::fs::create_dir_all(&theirs).unwrap();
    let linked = under.join(format!("lunarlight-check-1-0-{:016x}", 7));
    symlink(&theirs, &linked).unwrap();

    let kit = Kit::unpack_at(&under, "lunarlight-check-1-0", "{}", suffixes(&[7, 9])).unwrap();
    let directory = kit.directory().to_owned();
    assert_eq!(
        directory,
        under.join(format!("lunarlight-check-1-0-{:016x}", 9))
    );
    let mode = directory.metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    drop(kit);

    assert_eq!(
        std::fs::read_to_string(planted.join("scripts/fuzz.sh")).unwrap(),
        "theirs"
    );
    assert_eq!(theirs.read_dir().unwrap().count(), 0);
    assert!(std::fs::symlink_metadata(&linked).unwrap().is_symlink());
    std::fs::remove_dir_all(&under).unwrap();
}

#[test]
fn every_name_taken_is_refused_and_nothing_of_it_removed() {
    let under = scratch("refused");
    let first = "lunarlight-check-1-0";
    std::fs::create_dir_all(under.join(first)).unwrap();
    std::fs::create_dir_all(under.join(format!("{first}-{:016x}", 3))).unwrap();

    let error = Kit::unpack_at(&under, first, "{}", || 3).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::AlreadyExists);
    assert!(
        error
            .to_string()
            .contains(&format!("every one of {MOST_TRIES} names"))
    );
    assert!(under.join(first).is_dir());
    assert!(under.join(format!("{first}-{:016x}", 3)).is_dir());

    // The last of the tries is still one.
    let kit = Kit::unpack_at(&under, first, "{}", suffixes(&[3, 3, 3, 3, 3, 3, 4])).unwrap();
    assert_eq!(kit.directory(), under.join(format!("{first}-{:016x}", 4)));
    drop(kit);
    std::fs::remove_dir_all(&under).unwrap();
}

#[test]
fn a_directory_that_cannot_be_made_is_said() {
    let under = scratch("unmade");
    std::fs::write(under.join("file"), "").unwrap();
    let error = Kit::unpack(&under.join("file"), "{}").unwrap_err();
    assert_ne!(error.kind(), ErrorKind::AlreadyExists);
    std::fs::remove_dir_all(&under).unwrap();
}

#[test]
fn each_suffix_is_drawn_afresh() {
    assert_ne!(random(), random());
}
