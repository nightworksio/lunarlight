use lunarlight_forge::Api;

use super::*;

fn files() -> BranchFiles<()> {
    let repository = Api::gitlab().repository("acme/app").unwrap();
    BranchFiles::new(repository, "state", ()).unwrap()
}

fn below(path: &str) -> Below {
    Below::new(path).unwrap()
}

#[test]
fn a_stage_counts_what_it_was_handed() {
    let files = files();
    let stage = files.stage();
    assert!(stage.is_empty());
    assert_eq!(stage.len(), 0);
    let stage = stage
        .put(&below("a"), b"one".to_vec(), Expect::Absent)
        .remove(&below("b"), Revision::new("r1"));
    assert!(!stage.is_empty());
    assert_eq!(stage.len(), 2);
    assert_eq!(stage.checked(), Ok(()));
    assert_eq!(stage.message, "Write the files");
    assert_eq!(stage.message("Move the state").message, "Move the state");
}

#[test]
fn a_stage_of_no_file_of_a_kept_name_or_of_one_path_twice_is_refused() {
    let files = files();
    let none = files.stage().checked().unwrap_err();
    assert_eq!(none.reason(), FilesErrorKind::Refused);
    assert_eq!(
        (none.path(), none.detail()),
        (".", "the stage names no file")
    );
    let kept = files
        .stage()
        .put(&below("a/.gitkeep"), Vec::new(), Expect::Absent)
        .checked()
        .unwrap_err();
    assert_eq!(kept.path(), "a/.gitkeep");
    let guard = files
        .stage()
        .remove(&below(".guard/a"), Revision::new("r1"))
        .checked()
        .unwrap_err();
    assert_eq!(guard.path(), ".guard/a");
    let twice = files
        .stage()
        .put(&below("a"), Vec::new(), Expect::Absent)
        .put(&below("b"), Vec::new(), Expect::Absent)
        .remove(&below("a"), Revision::new("r1"))
        .checked()
        .unwrap_err();
    assert_eq!(twice.reason(), FilesErrorKind::Refused);
    assert_eq!(
        (twice.path(), twice.detail()),
        ("a", "the stage names it twice")
    );
}

#[test]
fn a_stage_shows_what_each_file_holds_by_its_length_alone() {
    let files = files();
    let stage = files
        .stage()
        .put(
            &below("token"),
            b"hunter2-correct-horse".to_vec(),
            Expect::Absent,
        )
        .remove(&below("old"), Revision::new("r1"));
    let shown = format!("{stage:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(shown.contains("put token: 21 bytes"), "{shown}");
    assert!(shown.contains("remove old"), "{shown}");
    assert!(shown.contains("branch: \"state\""), "{shown}");
}

#[test]
fn what_a_stage_came_to_names_its_commit() {
    let landed = Landed {
        commit: "c1".to_owned(),
    };
    assert_eq!(landed.commit(), "c1");
}
