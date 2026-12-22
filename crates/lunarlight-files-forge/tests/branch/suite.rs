//! The suite every files port passes, on each forge.

use lunarlight_files::{Entry, Files as _, Place};
use lunarlight_forge::Forge;
use lunarlight_testkit::conformance::files_conformance;

use super::stand::Stand;
use super::{FORGES, below, driven, files};

#[test]
fn a_branch_passes_the_suite_of_every_files_port_and_again_over_what_a_run_left() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand);
        for run in 0..2 {
            let passed = driven(files_conformance().run(&files));
            assert!(passed.is_ok(), "{forge:?}, run {run}: {passed:?}");
        }
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
        // Another's file at the root of the branch is as it was.
        assert_eq!(
            stand.file("README.md").as_deref(),
            Some(&b"What the branch holds.\n"[..])
        );
    }
}

#[test]
fn a_directory_of_a_branch_passes_the_suite_and_reaches_nothing_beside_it() {
    for forge in FORGES {
        let stand = Stand::new(forge);
        let files = files(&stand).below(&below("kept/here"));
        let passed = driven(files_conformance().run(&files));
        assert!(passed.is_ok(), "{forge:?}: {passed:?}");
        assert_eq!(stand.strays(), Vec::<String>::new(), "{forge:?}");
        for path in stand.paths() {
            let guard = forge == Forge::GitLab && path.starts_with(".guard/");
            let inside = path.starts_with("kept/here/") || path == "README.md";
            assert!(inside || guard, "{forge:?}: {path}");
        }
        let root = driven(files.list(Place::Root, 16)).unwrap().unwrap();
        let names: Vec<&str> = root.iter().map(Entry::name).collect();
        assert_eq!(names, ["lunarlight-conformance"], "{forge:?}");
    }
}
