//! The store against the model of the forges in `model.rs`.

use std::error::Error as _;

use lunarlight_forge::{
    Api, Change, Forge, Limits, MOST_CHANGED, Repository, Revision, Token, public_api,
};
use lunarlight_http::{UnansweredKind, run};
use lunarlight_secret::Secret;
use lunarlight_store::{FailedKind, Kv as _, MOST_KEY_BYTES, Pair, StoreError, Versionstamp};
use lunarlight_store_forge::{BranchKv, Moving, NoBranch};
use lunarlight_testkit::FakeRandom;
use lunarlight_testkit::conformance::{
    kv_conformance, lease_conformance, limit_conformance, reads_a_longer_key,
};

use crate::model::{BRANCH, Failing, Model};

/// The repository on `forge`, its token given and its pages of `page` items.
pub(crate) fn repository(forge: Forge, page: usize) -> Repository {
    let api = Api::at(forge, public_api(forge)).unwrap();
    let token = Token::Access(Secret::new("the token".to_owned()));
    api.token(token)
        .unwrap()
        .limits(Limits::default().page(page))
        .repository("acme/app")
        .unwrap()
}

/// The same `repository`, each answer read within `most` bytes.
pub(crate) fn within(repository: &Repository, most: usize) -> Repository {
    let limits = Limits::default().answer(most);
    let api = repository.api().clone().limits(limits);
    api.repository(repository.path()).unwrap()
}

/// The store below `state/kv` of the model's branch.
pub(crate) fn store(model: &Model, repository: Repository) -> BranchKv<&Model, FakeRandom> {
    BranchKv::new(repository, BRANCH, model, FakeRandom::seeded(7))
        .unwrap()
        .below("state/kv")
        .unwrap()
}

/// The key of the one part `name`.
pub(crate) fn at(name: &str) -> Vec<String> {
    vec![name.to_owned()]
}

/// How many requests of `model` are `asked`, a method and a URL below the
/// repository.
fn count(model: &Model, asked: &str) -> usize {
    model.asked().iter().filter(|seen| *seen == asked).count()
}

/// The URL below the repository that `forge` reads the branch at.
fn branch_of(forge: Forge) -> String {
    if forge == Forge::GitLab {
        format!("GET /repository/branches/{BRANCH}")
    } else {
        format!("GET /branches/{BRANCH}")
    }
}

pub(crate) const FORGES: [Forge; 3] = [Forge::GitHub, Forge::GitLab, Forge::Forgejo];

#[tokio::test]
async fn a_branch_on_each_forge_passes_the_suites() {
    for forge in FORGES {
        let repository = repository(forge, 2);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        kv_conformance().run(&kv).await.unwrap();
        lease_conformance().run(&kv).await.unwrap();
        limit_conformance().run(&kv).await.unwrap();
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
        assert!(model.asked().len() > 100, "{forge:?}");
    }
}

/// The file of a longer key is laid as a store with no bound laid it.
#[tokio::test]
async fn a_file_under_a_longer_key_is_read_and_deleted() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        // Three parts, each in a directory of its own.
        let part = "k".repeat(200);
        let longer = vec![part.clone(), part.clone(), part.clone()];
        let stamp = "0".repeat(32);
        let directory = format!("state/kv/_{part}/_{part}/_{part}");
        let content = format!("{stamp}\nleft").into_bytes();
        let mut files = vec![(format!("{directory}/value"), Some(content))];
        // The mark the store leaves beside a value on GitLab.
        if forge == Forge::GitLab {
            let mark = format!("{directory}/stamp-{stamp}");
            files.push((mark, Some(stamp.clone().into_bytes())));
        }
        model.put_together(files);
        reads_a_longer_key(&kv, &longer, b"left").await.unwrap();
    }
}

#[tokio::test]
async fn a_key_no_file_s_path_holds_is_absent_and_no_forge_is_asked_of_it() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let longer = vec![".".repeat(4096)];
        let refused = kv.set_if(&longer, Vec::new(), None).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused, "{forge:?}");
        assert_eq!(kv.get(&longer).await, Ok(None), "{forge:?}");
        let gone = kv.delete_if(&longer, Versionstamp("0".repeat(32))).await;
        assert_eq!(gone, Ok(false), "{forge:?}");
        assert_eq!(kv.list(&longer).await, Ok(Vec::new()), "{forge:?}");
        assert_eq!(kv.parts(&longer).await, Ok(Vec::new()), "{forge:?}");
        for partless in [
            kv.get(&[]).await.err(),
            kv.delete_if(&[], Versionstamp(String::new())).await.err(),
        ] {
            assert_eq!(partless, Some(StoreError::partless()));
        }
        assert_eq!(model.asked(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn a_store_at_the_root_of_its_branch_passes_the_suite_beside_another_s_files() {
    for forge in FORGES {
        let repository = repository(forge, 3);
        let model = Model::new(&repository);
        for path in [
            "README.md",
            "_a/notes",
            "_A/value",
            "docs/_a/value",
            "_a%2/value",
        ] {
            model.put(path, b"another's");
        }
        let kv = BranchKv::new(repository, BRANCH, &model, FakeRandom::seeded(1)).unwrap();
        kv_conformance().run(&kv).await.unwrap();
        // What the suite left is listed, and nothing another wrote.
        let listed = kv.list(&[]).await.unwrap();
        assert!(!listed.is_empty(), "{forge:?}");
        assert!(
            listed
                .iter()
                .all(|pair| pair.key[0] == "lunarlight-conformance")
        );
        assert_eq!(model.file("README.md").unwrap(), b"another's");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn a_value_written_back_as_it_was_has_another_stamp() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let key = vec!["Jobs".to_owned(), "nightly run".to_owned()];
        let first = kv
            .set_if(&key, b"idle".to_vec(), None)
            .await
            .unwrap()
            .unwrap();
        let path = "state/kv/_%4Aobs/_nightly%20run/value";
        let file = model.file(path).unwrap();
        assert_eq!(file, [first.0.as_bytes(), b"\nidle"].concat());
        let second = kv
            .set_if(&key, b"busy".to_vec(), Some(first.clone()))
            .await
            .unwrap()
            .unwrap();
        let third = kv
            .set_if(&key, b"idle".to_vec(), Some(second))
            .await
            .unwrap()
            .unwrap();
        assert_ne!(model.file(path).unwrap(), file);
        assert_ne!(third, first);
        // The value is what it was when `first` was answered, and still the
        // write that saw it is refused.
        assert_eq!(
            kv.set_if(&key, b"lost".to_vec(), Some(first.clone()))
                .await
                .unwrap(),
            None
        );
        assert!(!kv.delete_if(&key, first).await.unwrap());
        assert_eq!(kv.get(&key).await.unwrap().unwrap().value, b"idle");
    }
}

#[tokio::test]
async fn a_value_on_gitlab_is_kept_beside_the_mark_of_its_stamp() {
    let repository = repository(Forge::GitLab, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository);
    let key = at("a");
    let mark = |stamp: &Versionstamp| format!("state/kv/_a/stamp-{}", stamp.0);
    let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap();
    assert_eq!(model.file(&mark(&made)).unwrap(), made.0.as_bytes());
    let replaced = kv
        .set_if(&key, b"2".to_vec(), Some(made.clone()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(model.file(&mark(&made)), None);
    assert!(model.file(&mark(&replaced)).is_some());
    assert_eq!(kv.list(&[]).await.unwrap().len(), 1);
    assert!(kv.delete_if(&key, replaced.clone()).await.unwrap());
    assert_eq!(model.file(&mark(&replaced)), None);
    assert_eq!(model.file("state/kv/_a/value"), None);
    assert_eq!(model.strays(), Vec::<String>::new());
}

#[tokio::test]
async fn a_write_on_gitlab_another_landed_before_after_its_check_is_refused() {
    let repository = repository(Forge::GitLab, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository);
    let key = at("a");
    let path = "state/kv/_a/value";
    let mark = |stamp: &str| format!("state/kv/_a/stamp-{stamp}");
    let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap();
    // Another store's write of the key, which read the same stamp, lands
    // once GitLab checked this write's `last_commit_id`s.
    let theirs = "ffffffffffffffffffffffffffffffff";
    model.landing(vec![
        (
            path.to_owned(),
            Some(format!("{theirs}\ntheirs").into_bytes()),
        ),
        (mark(&made.0), None),
        (mark(theirs), Some(theirs.as_bytes().to_vec())),
    ]);
    let lost = kv.set_if(&key, b"2".to_vec(), Some(made.clone())).await;
    assert_eq!(lost.unwrap(), None);
    assert_eq!(
        model.file(path).unwrap(),
        format!("{theirs}\ntheirs").as_bytes()
    );
    let theirs = Versionstamp(theirs.to_owned());
    assert!(!kv.delete_if(&key, made).await.unwrap());
    // A commit of another file alone between the check and the commit
    // leaves the write to be made on the head it moved the branch to.
    model.landing(vec![("state/kv/_b/value".to_owned(), Some(b"x".to_vec()))]);
    let written = kv.set_if(&key, b"3".to_vec(), Some(theirs)).await.unwrap();
    assert!(written.is_some());
    assert_eq!(kv.get(&key).await.unwrap().unwrap().value, b"3");
    assert_eq!(model.strays(), Vec::<String>::new());
}

#[tokio::test]
async fn the_branch_is_read_before_the_first_write_and_after_a_conflict_alone() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let key = at("a");
        let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap();
        let replaced = kv
            .set_if(&key, b"2".to_vec(), Some(made))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(count(&model, &branch_of(forge)), 1, "{forge:?}");
        model.busy(4);
        let written = kv
            .set_if(&key, b"3".to_vec(), Some(replaced))
            .await
            .unwrap();
        assert!(written.is_some(), "{forge:?}");
        assert_eq!(count(&model, &branch_of(forge)), 5, "{forge:?}");
        assert_eq!(kv.get(&key).await.unwrap().unwrap().value, b"3");
        assert_eq!(model.messages().len(), 3);
    }
}

#[tokio::test]
async fn a_write_refused_five_times_while_the_file_holds_what_it_expects_is_given_up() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let key = at("a");
        model.busy(5);
        let refused = kv.set_if(&key, b"1".to_vec(), None).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Unavailable);
        assert!(refused.reason().contains("5 times"), "{}", refused.reason());
        assert_eq!(kv.get(&key).await.unwrap(), None);
        let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap();
        model.busy(5);
        let refused = kv.delete_if(&key, made.clone()).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Unavailable);
        assert!(kv.delete_if(&key, made).await.unwrap());
    }
}

#[tokio::test]
async fn a_write_on_a_branch_that_is_not_there_is_refused() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository).branchless();
        let kv = store(&model, repository);
        let key = at("a");
        assert_eq!(kv.get(&key).await.unwrap(), None);
        assert_eq!(kv.list(&[]).await.unwrap(), Vec::new());
        let refused = kv.set_if(&key, b"1".to_vec(), None).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert!(NoBranch::caused(&refused), "{forge:?}");
        assert_eq!(NoBranch.kind(), "no_branch");
        assert!(
            refused.reason().contains("branch is not there"),
            "{}",
            refused.reason()
        );
        assert_eq!(refused.source().unwrap().to_string(), refused.reason());
        let another = kv.set_if(&[], b"1".to_vec(), None).await.unwrap_err();
        assert!(!NoBranch::caused(&another), "{forge:?}");
        let refused = kv
            .delete_if(&key, Versionstamp("s".to_owned()))
            .await
            .unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert_eq!(model.messages(), Vec::<String>::new());
    }
}

#[tokio::test]
async fn a_file_gone_since_it_was_read_is_absent() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let key = at("a");
        let path = "state/kv/_a/value";
        let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap();
        model.vanishing_before_write(path);
        assert!(
            !kv.delete_if(&key, made.clone()).await.unwrap(),
            "{forge:?}"
        );
        let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap();
        model.vanishing_before_write(path);
        assert_eq!(
            kv.set_if(&key, b"2".to_vec(), Some(made)).await.unwrap(),
            None
        );
        kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap();
        kv.set_if(&at("b"), b"2".to_vec(), None)
            .await
            .unwrap()
            .unwrap();
        model.vanishing_after_tree(path);
        let listed = kv.list(&[]).await.unwrap();
        assert_eq!(listed.len(), 1, "{forge:?}");
        assert_eq!(
            (listed[0].key.clone(), listed[0].value.clone()),
            (at("b"), b"2".to_vec())
        );
    }
}

#[tokio::test]
async fn a_file_another_wrote_at_a_key_s_path_is_refused() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        model.put("state/kv/_a/value", b"by hand");
        let refused = kv.get(&at("a")).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Foreign);
        assert!(refused.reason().contains("no write stamp"));
        assert_eq!(kv.list(&[]).await.unwrap_err(), refused);
        assert_eq!(
            kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap_err(),
            refused
        );
        assert_eq!(model.file("state/kv/_a/value").unwrap(), b"by hand");
    }
}

#[tokio::test]
async fn a_value_is_held_to_what_is_read_back_at_the_longest_path_a_key_has() {
    for forge in FORGES {
        let whole = repository(forge, 100);
        let model = Model::new(&whole);
        let kv = store(&model, within(&whole, 200_000));
        // The longest path, state/kv/ and one part of 511 bytes each escaped
        // in three, in seven names, is 1,561 bytes, 32 times; 4,096 beside
        // them leave 145,952 bytes, of which 141,242 of base64 with their
        // line ends, 105,930 bytes of file, 33 of them its stamp.
        assert_eq!(kv.most_value(), 105_897, "{forge:?}");
        let largest = vec![0xff; kv.most_value()];
        let longest = vec![".".repeat(MOST_KEY_BYTES - 1)];
        let made = kv.set_if(&longest, largest.clone(), None).await.unwrap();
        assert!(made.is_some(), "{forge:?}");
        assert_eq!(kv.get(&longest).await.unwrap().unwrap().value, largest);
        let larger = vec![0xff; kv.most_value() + 1];
        let pair = |value: &[u8]| Pair {
            key: at("a"),
            value: value.to_vec(),
        };
        let asked = model.asked().len();
        let expected = lunarlight_store::value_held(&larger, kv.most_value()).err();
        for refused in [
            kv.set_if(&at("a"), larger.clone(), None).await.err(),
            kv.import(vec![pair(&larger)]).await.err(),
            kv.moving(vec![Moving::new(pair(&larger))]).await.err(),
            kv.creating(Change::new("m"), &at("a"), &larger).err(),
        ] {
            assert_eq!(refused, expected, "{forge:?}");
        }
        assert_eq!(model.asked().len(), asked, "{forge:?}");
    }
}

#[tokio::test]
async fn a_tree_longer_than_is_read_is_refused() {
    let github = repository(Forge::GitHub, 100);
    let model = Model::new(&github);
    let kv = store(&model, github);
    kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap();
    model.truncated();
    let refused = kv.list(&[]).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert!(refused.reason().contains("longer than is read"));
    for forge in [Forge::GitLab, Forge::Forgejo] {
        let api = repository(forge, 2).api().clone();
        let limited = api.limits(Limits::default().page(2).items(3));
        let repository = limited.repository("acme/app").unwrap();
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        for name in ["a", "b"] {
            kv.set_if(&at(name), b"1".to_vec(), None).await.unwrap();
        }
        let refused = kv.list(&[]).await.unwrap_err();
        assert!(
            refused.reason().contains("longer than is read"),
            "{forge:?}"
        );
        assert_eq!(kv.list(&at("a")).await.unwrap(), Vec::new());
    }
}

#[tokio::test]
async fn what_the_forge_may_answer_later_is_unavailable_and_the_rest_refused() {
    let cases: [(Failing, FailedKind); 6] = [
        (
            Failing::Answer(429, "{}", &[("Retry-After", "30")]),
            FailedKind::Unavailable,
        ),
        (Failing::Answer(503, "{}", &[]), FailedKind::Unavailable),
        (Failing::Answer(500, "{}", &[]), FailedKind::Unavailable),
        (Failing::Answer(401, "{}", &[]), FailedKind::Refused),
        (
            Failing::Unanswered(UnansweredKind::TimedOut),
            FailedKind::Unavailable,
        ),
        (
            Failing::Unanswered(UnansweredKind::Refused),
            FailedKind::Refused,
        ),
    ];
    for (failing, failed) in cases {
        let repository = repository(Forge::GitHub, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        model.failing(failing);
        assert_eq!(kv.get(&at("a")).await.unwrap_err().failed(), failed);
    }
    for (status, failed) in [(500, FailedKind::Unavailable), (403, FailedKind::Refused)] {
        let repository = repository(Forge::GitLab, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let key = at("a");
        let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap();
        model.failing_write(status);
        let refused = kv
            .set_if(&key, b"2".to_vec(), Some(made))
            .await
            .unwrap_err();
        assert_eq!(refused.failed(), failed, "{status}");
        assert_eq!(count(&model, "POST /repository/commits"), 2);
    }
}

#[tokio::test]
async fn a_write_whose_stamp_cannot_be_drawn_is_unavailable_and_writes_nothing() {
    let repository = repository(Forge::Forgejo, 100);
    let model = Model::new(&repository);
    let kv = BranchKv::new(repository, BRANCH, &model, FakeRandom::of([])).unwrap();
    let refused = kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Unavailable);
    assert_eq!(model.messages(), Vec::<String>::new());
}

#[tokio::test]
async fn each_commit_is_made_with_the_message_given() {
    let repository = repository(Forge::GitLab, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository)
        .message("chore: state [skip ci]")
        .unwrap();
    let made = kv
        .set_if(&at("a"), b"1".to_vec(), None)
        .await
        .unwrap()
        .unwrap();
    assert!(kv.delete_if(&at("a"), made).await.unwrap());
    assert_eq!(model.messages(), ["chore: state [skip ci]"; 2]);
    let repository = self::repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    store(&model, repository)
        .set_if(&at("a"), b"1".to_vec(), None)
        .await
        .unwrap();
    assert_eq!(model.messages(), ["Write the stored values"]);
}

#[tokio::test]
async fn each_key_s_commit_is_made_with_the_message_the_caller_gives_it() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository)
            .message_for(|key| match key {
                [silent] if silent == "silent" => " \n".to_owned(),
                key => format!("state: {}", key.join("/")),
            })
            .message("Fill the store")
            .unwrap();
        let key = vec!["jobs".to_owned(), "Nightly".to_owned()];
        let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap();
        assert!(kv.delete_if(&key, made.unwrap()).await.unwrap());
        // A commit of many values has no one key.
        let pairs = vec![Pair {
            key: at("a"),
            value: b"1".to_vec(),
        }];
        kv.import(pairs).await.unwrap();
        assert_eq!(
            model.messages(),
            [
                "state: jobs/Nightly",
                "state: jobs/Nightly",
                "Fill the store"
            ],
            "{forge:?}"
        );
        let asked = model.asked().len();
        let stamp = Versionstamp("s".to_owned());
        for refused in [
            kv.set_if(&at("silent"), b"1".to_vec(), None)
                .await
                .unwrap_err(),
            kv.delete_if(&at("silent"), stamp).await.unwrap_err(),
        ] {
            assert_eq!(refused.failed(), FailedKind::Refused);
            assert!(refused.reason().contains("message is empty"));
        }
        assert_eq!(model.asked().len(), asked, "{forge:?}");
    }
}

#[test]
fn a_store_is_named_as_the_forge_takes_names() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    let refused = |made: Result<BranchKv<&Model, FakeRandom>, StoreError>| {
        let refused = made.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused);
        refused.reason().to_owned()
    };
    let new =
        |branch: &str| BranchKv::new(repository.clone(), branch, &model, FakeRandom::seeded(1));
    for branch in ["", ".", ".."] {
        assert!(refused(new(branch)).contains("names nothing"));
    }
    for directory in ["", "/a", "a/", "a//b", "a/../b"] {
        let made = new(BRANCH).unwrap().below(directory);
        assert!(refused(made).contains("path"), "{directory}");
    }
    for message in ["", " \n"] {
        assert!(refused(new(BRANCH).unwrap().message(message)).contains("empty"));
    }
    let kv = new(BRANCH).unwrap().below("a/b").unwrap();
    let shown = format!("{kv:?}");
    assert_eq!(
        shown,
        r#"BranchKv { forge: GitHub, repository: "acme/app", branch: "state", root: "a/b", .. }"#
    );
    assert!(!shown.contains("the token"));
}

#[tokio::test]
async fn a_store_on_github_reads_its_own_writes_while_the_branch_answers_late() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository);
    model.lagging(1);
    let key = at("a");
    let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap();
    assert_eq!(kv.get(&key).await.unwrap().unwrap().value, b"1");
    let pairs = kv.list(&[]).await.unwrap();
    assert_eq!((pairs.len(), pairs[0].value.as_slice()), (1, &b"1"[..]));
    let replaced = kv
        .set_if(&key, b"2".to_vec(), Some(made))
        .await
        .unwrap()
        .unwrap();
    let stamped = kv.get(&key).await.unwrap().unwrap();
    assert_eq!(
        (stamped.value, &stamped.versionstamp),
        (b"2".to_vec(), &replaced)
    );
    assert_eq!(kv.list(&[]).await.unwrap()[0].value, b"2");
    assert!(kv.delete_if(&key, replaced).await.unwrap());
    assert_eq!(kv.get(&key).await.unwrap(), None);
    assert_eq!(kv.list(&[]).await.unwrap(), Vec::new());
    // Once the branch answers the write, it is read there.
    model.lagging(0);
    kv.set_if(&key, b"3".to_vec(), None).await.unwrap().unwrap();
    let read = model.asked().len();
    assert_eq!(kv.get(&key).await.unwrap().unwrap().value, b"3");
    assert_eq!(model.asked().len(), read + 1);
    assert_eq!(model.strays(), Vec::<String>::new());
}

#[tokio::test]
async fn a_store_on_github_sees_another_s_write_after_its_own() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository.clone());
    let other = BranchKv::new(repository, BRANCH, &model, FakeRandom::seeded(9))
        .unwrap()
        .below("state/kv")
        .unwrap();
    model.lagging(1);
    let key = at("a");
    let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap();
    model.lagging(0);
    let theirs = other
        .set_if(&key, b"2".to_vec(), Some(made.clone()))
        .await
        .unwrap()
        .unwrap();
    model.lagging(1);
    // The branch answers the file as this store wrote it, before the
    // other's write: no revision the file had before this store's write, so
    // it is taken as the branch's, and the store's write over it is refused.
    assert_eq!(kv.get(&key).await.unwrap().unwrap().value, b"1");
    model.lagging(0);
    assert_eq!(
        kv.set_if(&key, b"3".to_vec(), Some(made)).await.unwrap(),
        None
    );
    let stamped = kv.get(&key).await.unwrap().unwrap();
    assert_eq!(
        (stamped.value, stamped.versionstamp),
        (b"2".to_vec(), theirs)
    );
}

#[tokio::test]
async fn a_branch_on_github_that_answers_late_passes_the_suites() {
    for lag in [1, 3] {
        let repository = repository(Forge::GitHub, 2);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        model.lagging(lag);
        kv_conformance().run(&kv).await.unwrap();
        lease_conformance().run(&kv).await.unwrap();
        limit_conformance().run(&kv).await.unwrap();
        assert_eq!(model.strays(), Vec::<String>::new(), "{lag}");
    }
}

/// How many of `asked` read a file through the REST API, and how many ask
/// a GraphQL API.
fn read(asked: &[String]) -> (usize, usize) {
    let files = asked
        .iter()
        .filter(|seen| seen.contains("/contents/") || seen.contains("/repository/files/"))
        .count();
    let queries = asked
        .iter()
        .filter(|seen| seen.ends_with("/graphql"))
        .count();
    (files, queries)
}

#[tokio::test]
async fn a_list_reads_the_values_through_graphql_where_the_forge_has_it() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        for at in 0..150 {
            let key = vec!["k".to_owned(), at.to_string()];
            kv.set_if(&key, at.to_string().into_bytes(), None)
                .await
                .unwrap();
        }
        // A value that is not text is read through the REST API.
        kv.set_if(&at("binary"), vec![0xff, 0xfe], None)
            .await
            .unwrap();
        let asked = model.asked().len();
        let mut listed = kv.list(&[]).await.unwrap();
        listed.sort_by(|one, other| one.key.cmp(&other.key));
        assert_eq!(listed.len(), 151, "{forge:?}");
        assert_eq!(listed[0].key, at("binary"));
        assert_eq!(listed[0].value, [0xff, 0xfe]);
        assert_eq!(listed[1].value, b"0");
        let (files, queries) = read(&model.asked()[asked..]);
        let graphql = forge != Forge::Forgejo;
        if graphql {
            assert_eq!((files, queries), (1, 2), "{forge:?}");
        } else {
            assert_eq!((files, queries), (151, 0));
        }
        let asked = model.asked().len();
        let keys = kv.keys(&at("k")).await.unwrap();
        assert_eq!(keys.len(), 150, "{forge:?}");
        assert!(keys.iter().all(|key| key.len() == 2 && key[0] == "k"));
        assert_eq!(read(&model.asked()[asked..]), (0, 0), "{forge:?}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn a_list_whose_query_is_refused_reads_each_value_through_rest() {
    for forge in [Forge::GitHub, Forge::GitLab] {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        for name in ["a", "b"] {
            kv.set_if(&at(name), b"1".to_vec(), None).await.unwrap();
        }
        model.refusing_graphql(Some(403));
        assert_eq!(kv.list(&[]).await.unwrap().len(), 2, "{forge:?}");
        // An answer of no data and no errors says nothing of any file.
        model.refusing_graphql(Some(200));
        assert_eq!(kv.list(&[]).await.unwrap().len(), 2, "{forge:?}");
        model.refusing_graphql(Some(502));
        let refused = kv.list(&[]).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Unavailable, "{forge:?}");
        model.refusing_graphql(None);
        model.put("state/kv/_c/value", b"by hand");
        let refused = kv.list(&[]).await.unwrap_err();
        assert!(refused.reason().contains("no write stamp"), "{forge:?}");
        assert_eq!(kv.keys(&[]).await.unwrap().len(), 3);
    }
}

#[tokio::test]
async fn a_gitlab_project_named_by_its_number_is_listed_through_rest() {
    let api = repository(Forge::GitLab, 100).api().clone();
    let repository = api.project(42).unwrap();
    let model = Model::new(&repository);
    let kv = store(&model, repository);
    for name in ["a", "b"] {
        kv.set_if(&at(name), b"1".to_vec(), None).await.unwrap();
    }
    let asked = model.asked().len();
    assert_eq!(kv.list(&[]).await.unwrap().len(), 2);
    // The branch, its tree, and each file.
    assert_eq!(model.asked().len() - asked, 4);
    assert_eq!(model.strays(), Vec::<String>::new());
}

#[tokio::test]
async fn an_import_writes_many_values_a_commit_and_leaves_those_held() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let held = kv
            .set_if(&at("held"), b"kept".to_vec(), None)
            .await
            .unwrap()
            .unwrap();
        let mut pairs: Vec<Pair> = (0..150)
            .map(|at| Pair {
                key: vec!["k".to_owned(), at.to_string()],
                value: at.to_string().into_bytes(),
            })
            .collect();
        pairs.insert(
            1,
            Pair {
                key: at("held"),
                value: b"new".to_vec(),
            },
        );
        let commits = model.messages().len();
        let stamps = kv.import(pairs.clone()).await.unwrap();
        assert_eq!(stamps.len(), 151);
        assert_eq!(stamps[1], None);
        // A hundred files a commit: a value each, and on GitLab its mark.
        let made = if forge == Forge::GitLab { 3 } else { 2 };
        assert_eq!(model.messages().len() - commits, made, "{forge:?}");
        let stamped = kv.get(&pairs[2].key).await.unwrap().unwrap();
        assert_eq!(stamped.value, b"1");
        assert_eq!(Some(stamped.versionstamp.clone()), stamps[2]);
        let kept = kv.get(&at("held")).await.unwrap().unwrap();
        assert_eq!((kept.value, kept.versionstamp), (b"kept".to_vec(), held));
        // The imported value is written over as any other.
        let replaced = kv
            .set_if(&pairs[2].key, b"2".to_vec(), Some(stamped.versionstamp))
            .await
            .unwrap();
        assert!(replaced.is_some(), "{forge:?}");
        // Run again, it leaves every key, as each holds a value.
        let again = kv.import(pairs).await.unwrap();
        assert!(again.iter().all(Option::is_none), "{forge:?}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn an_import_of_as_many_values_as_a_commit_takes_is_one_commit() {
    for forge in [Forge::GitHub, Forge::Forgejo] {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let pairs: Vec<Pair> = (0..MOST_CHANGED)
            .map(|at| Pair {
                key: vec!["k".to_owned(), at.to_string()],
                value: b"1".to_vec(),
            })
            .collect();
        let commits = model.messages().len();
        assert_eq!(kv.import(pairs).await.unwrap().len(), MOST_CHANGED);
        assert_eq!(model.messages().len() - commits, 1, "{forge:?}");
    }
}

#[tokio::test]
async fn a_value_is_made_beside_another_s_change_in_one_commit() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository.clone());
        model.put("ledger/a.json", b"{}");
        let change = Change::new("Move the ledger into the store");
        let (change, stamp) = kv.creating(change, &at("a"), b"{}").unwrap();
        let old = model.revision("ledger/a.json").unwrap();
        let change = change.delete("ledger/a.json", Revision::new(old));
        assert_eq!(change.len(), if forge == Forge::GitLab { 3 } else { 2 });
        let flow = repository.commit_files(BRANCH, &change).unwrap();
        run(flow, &model).await.unwrap();
        let stamped = kv.get(&at("a")).await.unwrap().unwrap();
        assert_eq!(
            (stamped.value, stamped.versionstamp),
            (b"{}".to_vec(), stamp)
        );
        assert_eq!(model.file("ledger/a.json"), None);
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn an_import_of_a_key_twice_or_refused_midway_is_told() {
    let repository = repository(Forge::Forgejo, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository);
    let pair = |name: &str| Pair {
        key: at(name),
        value: b"1".to_vec(),
    };
    let refused = kv.import(vec![pair("a"), pair("a")]).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert!(refused.reason().contains("twice"));
    assert_eq!(model.asked(), Vec::<String>::new());
    let refused = kv
        .import(vec![Pair {
            key: Vec::new(),
            value: Vec::new(),
        }])
        .await;
    assert_eq!(refused.unwrap_err().failed(), FailedKind::Refused);
    let pairs: Vec<Pair> = (0..150).map(|at| pair(&at.to_string())).collect();
    model.busy(1);
    let refused = kv.import(pairs.clone()).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Unavailable);
    assert!(refused.reason().contains("run again"));
    assert_eq!(kv.import(pairs).await.unwrap().len(), 150);
    assert_eq!(kv.keys(&[]).await.unwrap().len(), 150);
    assert_eq!(kv.import(Vec::new()).await.unwrap(), Vec::new());
}
