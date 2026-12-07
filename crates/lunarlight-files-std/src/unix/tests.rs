use std::os::unix::fs::{MetadataExt as _, symlink};
use std::path::{Path, PathBuf};

use lunarlight_files::{FilesErrorKind, Kept};

use super::{read, remove, write};
use crate::Directory;
use crate::tests::{Scratch, below, names};

/// A root that holds a service's state, and a directory of the operator's
/// beside it that nothing may reach, holding a secret.
fn project(name: &str) -> (Scratch, PathBuf, PathBuf) {
    let dir = Scratch::new(name);
    let root = dir.path().join("root");
    std::fs::create_dir_all(root.join("config")).unwrap();
    std::fs::write(root.join("config/kept.json"), "state").unwrap();
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("kept.json"), "SECRET=kept").unwrap();
    (dir, root, elsewhere)
}

/// Whether the operator's directory holds its secret and nothing else, as
/// no refused or confined call may have changed it.
fn untouched(elsewhere: &Path) -> bool {
    std::fs::read_to_string(elsewhere.join("kept.json")).is_ok_and(|text| text == "SECRET=kept")
        && names(elsewhere) == ["kept.json"]
}

fn mode(path: &Path) -> u32 {
    std::fs::symlink_metadata(path).unwrap().mode() & 0o777
}

#[test]
fn a_link_at_the_files_name_is_neither_read_nor_followed() {
    let (_dir, root, elsewhere) = project("link-at-name");
    std::fs::remove_file(root.join("config/kept.json")).unwrap();
    symlink(elsewhere.join("kept.json"), root.join("config/kept.json")).unwrap();
    let files = Directory::new(&root);

    let refused = files
        .read_blocking(&below("config/kept.json"), 64)
        .unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Escaped, "{refused}");
    assert!(untouched(&elsewhere));
}

#[test]
fn a_link_on_the_way_is_refused_for_every_call() {
    let (_dir, root, elsewhere) = project("link-on-the-way");
    symlink(&elsewhere, root.join("linked")).unwrap();
    let files = Directory::new(&root);
    let at = below("linked/kept.json");

    for refused in [
        files.read_blocking(&at, 64).unwrap_err(),
        files
            .write_blocking(&at, b"theirs", Kept::SHARED)
            .unwrap_err(),
        files.remove_blocking(&at).unwrap_err(),
    ] {
        assert_eq!(refused.reason(), FilesErrorKind::Escaped, "{refused}");
    }
    assert!(untouched(&elsewhere));
}

#[test]
fn a_write_replaces_a_link_at_its_name_rather_than_writing_through_it() {
    let (_dir, root, elsewhere) = project("replace-link");
    std::fs::remove_file(root.join("config/kept.json")).unwrap();
    symlink(elsewhere.join("kept.json"), root.join("config/kept.json")).unwrap();
    let files = Directory::new(&root);

    files
        .write_blocking(&below("config/kept.json"), b"ours", Kept::OWNER)
        .unwrap();

    let landed = std::fs::symlink_metadata(root.join("config/kept.json")).unwrap();
    assert!(landed.is_file());
    assert_eq!(
        std::fs::read(root.join("config/kept.json")).unwrap(),
        b"ours"
    );
    assert!(untouched(&elsewhere));
}

#[test]
fn a_link_taken_away_leaves_what_it_points_at() {
    let (_dir, root, elsewhere) = project("remove-link");
    symlink(elsewhere.join("kept.json"), root.join("pointer")).unwrap();
    let files = Directory::new(&root);

    assert_eq!(files.remove_blocking(&below("pointer")), Ok(true));

    assert!(std::fs::symlink_metadata(root.join("pointer")).is_err());
    assert!(untouched(&elsewhere));
}

#[test]
fn a_pipe_at_the_files_name_is_refused_without_waiting_on_it() {
    let (_dir, root, _elsewhere) = project("pipe");
    let pipe = root.join("config/pipe");
    let made = std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap();
    assert!(made.success());
    let files = Directory::new(&root);

    let refused = files.read_blocking(&below("config/pipe"), 64).unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Escaped);
    assert_eq!(refused.detail(), "it is not a plain file");
}

#[test]
fn a_file_with_a_second_name_is_refused_only_where_asked() {
    let (_dir, root, elsewhere) = project("hard-link");
    std::fs::hard_link(elsewhere.join("kept.json"), root.join("linked.json")).unwrap();
    let at = below("linked.json");

    let read = Directory::new(&root).read_blocking(&at, 64);
    let refused = Directory::new(&root)
        .refusing_hard_links(true)
        .read_blocking(&at, 64)
        .unwrap_err();

    assert_eq!(read, Ok(Some(b"SECRET=kept".to_vec())));
    assert_eq!(refused.reason(), FilesErrorKind::Escaped);
    assert_eq!(refused.detail(), "it has more than one name");
    assert_eq!(
        Directory::new(&root)
            .refusing_hard_links(true)
            .read_blocking(&below("config/kept.json"), 64),
        Ok(Some(b"state".to_vec()))
    );
}

#[test]
fn a_file_and_the_directories_made_for_it_have_their_modes_exactly() {
    let dir = Scratch::new("modes");
    let files = Directory::new(dir.path());

    files
        .write_blocking(&below("private/state/kept"), b"x", Kept::OWNER)
        .unwrap();
    files
        .write_blocking(
            &below("shared/kept"),
            b"x",
            Kept::SHARED
                .with_file_mode(0o664)
                .with_directory_mode(0o775),
        )
        .unwrap();

    assert_eq!(mode(&dir.path().join("private")), 0o700);
    assert_eq!(mode(&dir.path().join("private/state")), 0o700);
    assert_eq!(mode(&dir.path().join("private/state/kept")), 0o600);
    assert_eq!(
        mode(&dir.path().join("shared")),
        0o775,
        "wider than the umask"
    );
    assert_eq!(mode(&dir.path().join("shared/kept")), 0o664);
}

#[test]
fn a_file_written_again_takes_the_mode_of_the_write_and_a_directory_there_keeps_its_own() {
    let dir = Scratch::new("modes-again");
    let files = Directory::new(dir.path());
    std::fs::create_dir(dir.path().join("there")).unwrap();
    std::fs::set_permissions(
        dir.path().join("there"),
        std::os::unix::fs::PermissionsExt::from_mode(0o751),
    )
    .unwrap();

    files
        .write_blocking(&below("there/kept"), b"x", Kept::SHARED)
        .unwrap();
    files
        .write_blocking(&below("there/kept"), b"y", Kept::OWNER)
        .unwrap();

    assert_eq!(mode(&dir.path().join("there")), 0o751);
    assert_eq!(mode(&dir.path().join("there/kept")), 0o600);
}

#[test]
fn a_write_asked_to_be_in_the_writers_own_refuses_somebody_elses_directory() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    // `/usr` is the system's, below a root that is the system's too.
    let files = Directory::new("/");
    let refused = files
        .write_blocking(
            &below("usr/lunarlight-files-never-written"),
            b"x",
            Kept::OWNER.making(false),
        )
        .unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::NotOwned, "{refused}");

    let dir = Scratch::new("owned");
    Directory::new(dir.path())
        .write_blocking(&below("mine/kept"), b"x", Kept::OWNER)
        .unwrap();
}

#[test]
fn a_write_the_platform_refuses_says_so_in_its_words() {
    let dir = Scratch::new("read-only");
    std::fs::create_dir(dir.path().join("closed")).unwrap();
    std::fs::set_permissions(
        dir.path().join("closed"),
        std::os::unix::fs::PermissionsExt::from_mode(0o500),
    )
    .unwrap();
    if rustix::process::geteuid().is_root() {
        return;
    }
    let files = Directory::new(dir.path());

    let refused = files
        .write_blocking(&below("closed/kept"), b"x", Kept::SHARED)
        .unwrap_err();
    let unmade = files
        .write_blocking(&below("closed/deeper/kept"), b"x", Kept::SHARED)
        .unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert!(refused.detail().contains("denied"), "{refused}");
    assert_eq!(unmade.reason(), FilesErrorKind::Refused);
    std::fs::set_permissions(
        dir.path().join("closed"),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
}

#[test]
fn a_root_that_is_a_file_is_refused() {
    let (_dir, root, _elsewhere) = project("root-file");
    let files = Directory::new(root.join("config/kept.json"));
    let refused = files.read_blocking(&below("x"), 8).unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Escaped);
}

#[test]
fn a_link_swapped_in_for_the_file_after_its_directory_was_reached_is_not_read() {
    let (dir, root, elsewhere) = project("race-read-name");
    let aside = dir.path().join("aside.json");
    let swap = || {
        std::fs::rename(root.join("config/kept.json"), &aside).unwrap();
        symlink(elsewhere.join("kept.json"), root.join("config/kept.json")).unwrap();
    };

    let refused = read(
        &Directory::new(&root),
        &below("config/kept.json"),
        64,
        &swap,
    )
    .unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Escaped);
    assert!(untouched(&elsewhere));
}

#[test]
fn a_link_swapped_in_above_the_file_after_it_was_reached_reaches_nothing_outside() {
    let (dir, root, elsewhere) = project("race-read-above");
    let aside = dir.path().join("aside");
    let swap = || {
        std::fs::rename(root.join("config"), &aside).unwrap();
        symlink(&elsewhere, root.join("config")).unwrap();
    };

    let read = read(
        &Directory::new(&root),
        &below("config/kept.json"),
        64,
        &swap,
    );

    assert_eq!(
        read,
        Ok(Some(b"state".to_vec())),
        "what was reached is what is read"
    );
}

#[test]
fn a_write_after_a_link_was_swapped_in_above_lands_where_the_walk_reached() {
    let (dir, root, elsewhere) = project("race-write-above");
    let aside = dir.path().join("aside");
    let swap = || {
        std::fs::rename(root.join("config"), &aside).unwrap();
        symlink(&elsewhere, root.join("config")).unwrap();
    };

    write(
        &Directory::new(&root),
        &below("config/kept.json"),
        b"ours",
        Kept::OWNER,
        &swap,
    )
    .unwrap();

    assert_eq!(std::fs::read(aside.join("kept.json")).unwrap(), b"ours");
    assert!(untouched(&elsewhere));
}

#[test]
fn a_link_planted_at_the_name_while_writing_is_replaced_and_not_followed() {
    let (_dir, root, elsewhere) = project("race-write-name");
    let plant = || {
        std::fs::remove_file(root.join("config/kept.json")).unwrap();
        symlink(elsewhere.join("kept.json"), root.join("config/kept.json")).unwrap();
    };

    write(
        &Directory::new(&root),
        &below("config/kept.json"),
        b"ours",
        Kept::OWNER,
        &plant,
    )
    .unwrap();

    assert!(
        std::fs::symlink_metadata(root.join("config/kept.json"))
            .unwrap()
            .is_file()
    );
    assert!(untouched(&elsewhere));
}

#[test]
fn a_removal_after_a_link_was_swapped_in_above_takes_nothing_outside() {
    let (dir, root, elsewhere) = project("race-remove-above");
    let aside = dir.path().join("aside");
    let swap = || {
        std::fs::rename(root.join("config"), &aside).unwrap();
        symlink(&elsewhere, root.join("config")).unwrap();
    };

    let removed = remove(&Directory::new(&root), &below("config/kept.json"), &swap);

    assert_eq!(removed, Ok(true));
    assert!(!aside.join("kept.json").exists());
    assert!(untouched(&elsewhere));
}

#[test]
fn a_file_that_grew_past_the_bound_after_its_directory_was_reached_is_refused() {
    let (_dir, root, _elsewhere) = project("growing");
    let grow = || std::fs::write(root.join("config/kept.json"), "state grown long").unwrap();

    let refused = read(&Directory::new(&root), &below("config/kept.json"), 5, &grow);

    assert_eq!(refused.unwrap_err().reason(), FilesErrorKind::TooLarge);
}
