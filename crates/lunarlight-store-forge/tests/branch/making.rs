//! A store that makes its branch where a write finds it not there, with no
//! history, against the model of the forges in `model.rs`.

use lunarlight_forge::{Change, Forge, Repository, Revision};
use lunarlight_store::{FailedKind, Kv as _};
use lunarlight_store_forge::{BranchKv, NoBranch};
use lunarlight_testkit::FakeRandom;
use lunarlight_testkit::conformance::kv_conformance;

use crate::model::{BRANCH, Model};
use crate::modelled::{at, repository};

/// The first commit of the branch: a README beside the store's directory.
fn first() -> Change {
    Change::new("Start the store").create("README.md", "What the branch holds.\n")
}

/// The store below `state/kv` of the model's branch, which makes the
/// branch where it is not there.
fn store(model: &Model, repository: Repository, seed: u64) -> BranchKv<&Model, FakeRandom> {
    BranchKv::new(repository, BRANCH, model, FakeRandom::seeded(seed))
        .unwrap()
        .below("state/kv")
        .unwrap()
        .making_branch(first())
        .unwrap()
}

/// The model of a repository on `forge` with no branch [`BRANCH`] that the
/// forge makes one in: on GitHub one that holds a commit, and on GitLab and
/// Forgejo one that holds none.
fn unbranched(repository: &Repository) -> Model {
    let model = Model::new(repository);
    if repository.forge() == Forge::GitHub {
        model.branchless()
    } else {
        model.empty()
    }
}

const FORGES: [Forge; 3] = [Forge::GitHub, Forge::GitLab, Forge::Forgejo];

#[tokio::test]
async fn a_store_makes_its_branch_with_its_first_commit_and_then_writes() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = unbranched(&repository);
        let kv = store(&model, repository, 7);
        assert_eq!(kv.get(&at("a")).await.unwrap(), None, "{forge:?}");
        let made = kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap();
        assert!(made.is_some(), "{forge:?}");
        assert_eq!(kv.get(&at("a")).await.unwrap().unwrap().value, b"1");
        assert_eq!(
            model.file("README.md").as_deref(),
            Some(&b"What the branch holds.\n"[..]),
            "{forge:?}"
        );
        assert_eq!(
            model.messages(),
            ["Start the store", "Write the stored values"],
            "{forge:?}"
        );
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
        // The branch is made once, and found from then on.
        kv.set_if(&at("b"), b"2".to_vec(), None).await.unwrap();
        assert_eq!(model.messages().len(), 3, "{forge:?}");
    }
}

#[tokio::test]
async fn a_store_that_makes_its_branch_passes_the_suite() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = unbranched(&repository);
        let kv = store(&model, repository, 7);
        kv_conformance().run(&kv).await.unwrap();
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
        let made = model.messages();
        let first = made.iter().filter(|made| *made == "Start the store");
        assert_eq!(first.count(), 1, "{forge:?}");
    }
}

#[tokio::test]
async fn of_two_stores_that_make_one_branch_one_makes_it_and_both_write() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = unbranched(&repository);
        let one = store(&model, repository.clone(), 1);
        let other = store(&model, repository, 2);
        let (a, b) = (at("a"), at("b"));
        let (a, b) = tokio::join!(
            one.set_if(&a, b"1".to_vec(), None),
            other.set_if(&b, b"2".to_vec(), None),
        );
        assert!(a.unwrap().is_some(), "{forge:?}");
        assert!(b.unwrap().is_some(), "{forge:?}");
        let made = model.messages();
        let first = made.iter().filter(|made| *made == "Start the store");
        assert_eq!(first.count(), 1, "{forge:?}: {made:?}");
        assert_eq!(one.get(&at("b")).await.unwrap().unwrap().value, b"2");
        assert_eq!(other.get(&at("a")).await.unwrap().unwrap().value, b"1");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn a_branch_another_made_that_is_not_read_yet_is_unavailable() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository).branchless();
    let kv = store(&model, repository, 7);
    model.taken();
    let refused = kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Unavailable);
    assert!(
        refused.reason().contains("not read there yet"),
        "{}",
        refused.reason()
    );
    // The next write makes it.
    assert!(
        kv.set_if(&at("a"), b"1".to_vec(), None)
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(
        model.messages(),
        ["Start the store", "Write the stored values"]
    );
}

#[tokio::test]
async fn a_branch_another_made_while_the_repository_was_read_is_written_on() {
    // On GitLab and Forgejo, another store's first commit lands between this
    // store's read of the branch and of the repository, which then holds a
    // commit, and the branch with it.
    for forge in [Forge::GitLab, Forge::Forgejo] {
        let repository = repository(forge, 100);
        let model = Model::new(&repository).empty();
        let kv = store(&model, repository, 7);
        model.first_on_read(vec![(
            "README.md".to_owned(),
            Some(b"Another's.\n".to_vec()),
        )]);
        let made = kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap();
        assert!(made.is_some(), "{forge:?}");
        assert_eq!(kv.get(&at("a")).await.unwrap().unwrap().value, b"1");
        assert_eq!(
            model.messages(),
            ["Start another store", "Write the stored values"],
            "{forge:?}"
        );
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn a_branch_the_forge_does_not_make_there_is_refused() {
    // GitLab and Forgejo make no branch with no history where a commit is,
    // and GitHub none where none is.
    let cases = [
        (Forge::GitLab, false),
        (Forge::Forgejo, false),
        (Forge::GitHub, true),
    ];
    for (forge, empty) in cases {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let model = if empty {
            model.empty()
        } else {
            model.branchless()
        };
        let kv = store(&model, repository, 7);
        let refused = kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused, "{forge:?}");
        // A branch made by hand mends it, but for a repository with no
        // commit, which takes one first.
        assert_eq!(NoBranch::caused(&refused), !empty, "{forge:?}");
        assert_eq!(model.messages(), Vec::<String>::new(), "{forge:?}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn a_branch_the_forge_refuses_to_make_is_refused_as_it_said() {
    // Refused as no conflict, and as nothing the forge cannot do, the
    // branch is not read again.
    let repository = repository(Forge::GitLab, 100);
    let model = Model::new(&repository).empty();
    let kv = store(&model, repository, 7);
    model.failing_write(403);
    let refused = kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    let asked = model.asked();
    assert!(
        asked.last().is_some_and(|last| last.starts_with("POST ")),
        "{asked:?}"
    );
    assert_eq!(model.messages(), Vec::<String>::new());
}

#[test]
fn a_first_commit_no_branch_can_begin_with_is_refused() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    let kv = || BranchKv::new(repository.clone(), BRANCH, &model, FakeRandom::seeded(7)).unwrap();
    let replacing = Change::new("m").update("README.md", "x", Revision::new("r"));
    for change in [
        replacing,
        Change::new("m"),
        Change::new(" ").create("a", "1"),
    ] {
        let refused = kv().making_branch(change).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
    }
}

#[test]
fn a_branch_named_as_git_names_none_is_refused_before_anything_is_asked() {
    // GitHub refuses such a name as it refuses a branch that is there,
    // which the store would take for another's having made it, on every
    // write.
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    for name in ["state.lock", "a..b", "x~1", "a b"] {
        let kv = BranchKv::new(repository.clone(), name, &model, FakeRandom::seeded(7)).unwrap();
        let refused = kv.making_branch(first()).unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused, "{name}");
    }
    assert_eq!(model.asked(), Vec::<String>::new());
}

#[test]
fn a_first_commit_of_a_file_at_the_store_s_paths_is_refused() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    let kv = || BranchKv::new(repository.clone(), BRANCH, &model, FakeRandom::seeded(7)).unwrap();
    for path in ["state/kv/_readme/value", "state/kv/_a", "state/kv", "state"] {
        let change = Change::new("m").create(path, "x");
        // Whichever is said first.
        let made = kv()
            .below("state/kv")
            .unwrap()
            .making_branch(change.clone());
        assert_eq!(made.unwrap_err().failed(), FailedKind::Refused, "{path}");
        let below = kv().making_branch(change).unwrap().below("state/kv");
        assert_eq!(below.unwrap_err().failed(), FailedKind::Refused, "{path}");
    }
    // At the branch's root, the directory of a part is the store's alone.
    let rooted = kv().making_branch(Change::new("m").create("_readme/value", "x"));
    assert_eq!(rooted.unwrap_err().failed(), FailedKind::Refused);
    assert!(
        kv().making_branch(Change::new("m").create("README.md", "x"))
            .is_ok()
    );
}

#[tokio::test]
async fn a_file_below_the_store_s_directory_by_another_name_is_passed_over() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository).branchless();
    let change = Change::new("Start the store")
        .create("state/kv/README.md", "What the store holds.\n")
        .create("state/README.md", "What the directory holds.\n");
    let kv = BranchKv::new(repository, BRANCH, &model, FakeRandom::seeded(7))
        .unwrap()
        .below("state/kv")
        .unwrap()
        .making_branch(change)
        .unwrap();
    kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap();
    let listed: Vec<_> = kv
        .list(&[])
        .await
        .unwrap()
        .into_iter()
        .map(|pair| pair.key)
        .collect();
    assert_eq!(listed, [at("a")]);
    assert_eq!(kv.keys(&[]).await.unwrap(), [at("a")]);
}
