//! What a store on GitHub reads at a path it made where the branch answers
//! no file: from before its write while the branch's head is before it,
//! and removed once the head holds the write, against the model of the
//! forges in `model.rs`.

use lunarlight_forge::{Forge, Repository};
use lunarlight_store::{FailedKind, Kv as _, Pair};
use lunarlight_store_forge::BranchKv;
use lunarlight_testkit::FakeRandom;

use crate::model::{BRANCH, Failing, Model};
use crate::modelled::{at, repository, store};

/// What GitHub answers of what it does not find, or does not find yet.
const NOT_FOUND: &str = r#"{"message":"Not Found"}"#;

/// Another store below the same directory of the model's branch.
fn other(model: &Model, repository: Repository) -> BranchKv<&Model, FakeRandom> {
    BranchKv::new(repository, BRANCH, model, FakeRandom::seeded(9))
        .unwrap()
        .below("state/kv")
        .unwrap()
}

/// How many of the requests `model` was asked from the `from`th on read
/// the branch, and how many compare two commits.
fn heads_asked(model: &Model, from: usize) -> (usize, usize) {
    let asked = model.asked().split_off(from);
    let branch = format!("GET /branches/{BRANCH}");
    let branches = asked.iter().filter(|asked| **asked == branch).count();
    let compared = asked
        .iter()
        .filter(|asked| asked.starts_with("GET /compare/"))
        .count();
    (branches, compared)
}

#[tokio::test]
async fn a_value_this_store_made_and_another_removed_is_read_as_removed() {
    for reader in ["get", "list", "keys", "parts", "write"] {
        let repository = repository(Forge::GitHub, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository.clone());
        let key = at("a");
        let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap();
        // The other's commit moves the branch past this store's write,
        // which this store has not read since.
        let removed = other(&model, repository).delete_if(&key, made).await;
        assert!(removed.unwrap(), "{reader}");
        // This store writes nothing else, so no path is pushed out of what
        // it keeps: the head alone tells it the file is gone.
        match reader {
            "get" => assert_eq!(kv.get(&key).await.unwrap(), None),
            "list" => assert_eq!(kv.list(&[]).await.unwrap(), Vec::<Pair>::new()),
            "keys" => {
                let keys = kv.keys(&[]).await.unwrap();
                assert_eq!(keys, Vec::<Vec<String>>::new());
            }
            "parts" => assert_eq!(kv.parts(&[]).await.unwrap(), Vec::<String>::new()),
            _ => {
                let made = kv.set_if(&key, b"2".to_vec(), None).await.unwrap();
                assert!(made.is_some());
            }
        }
        // The path is forgotten: the next read is of the branch alone.
        let asked = model.asked().len();
        let read = kv.get(&key).await.unwrap().map(|stamped| stamped.value);
        let wanted = (reader == "write").then(|| b"2".to_vec());
        assert_eq!(read, wanted, "{reader}");
        assert_eq!(model.asked().len(), asked + 1, "{reader}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{reader}");
    }
}

#[tokio::test]
async fn a_store_reads_what_it_made_while_the_branch_s_head_is_before_it() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository.clone());
    let other = other(&model, repository);
    other.set_if(&at("b"), b"b".to_vec(), None).await.unwrap();
    model.lagging(2);
    let made = kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap();
    other.set_if(&at("c"), b"c".to_vec(), None).await.unwrap();
    // The branch is answered at the other's first commit, which moved it,
    // and before this store's write.
    assert_eq!(kv.get(&at("a")).await.unwrap().unwrap().value, b"1");
    let pairs = kv.list(&[]).await.unwrap();
    let listed: Vec<(Vec<String>, &[u8])> = pairs
        .iter()
        .map(|pair| (pair.key.clone(), pair.value.as_slice()))
        .collect();
    assert_eq!(listed, [(at("a"), &b"1"[..]), (at("b"), &b"b"[..])]);
    assert_eq!(kv.keys(&[]).await.unwrap(), [at("a"), at("b")]);
    assert_eq!(kv.parts(&[]).await.unwrap(), ["a", "b"]);
    // A file the branch answers as it was before the write is no doubt,
    // and its head is not asked for.
    kv.set_if(&at("a"), b"2".to_vec(), made).await.unwrap();
    let asked = model.asked().len();
    assert_eq!(kv.get(&at("a")).await.unwrap().unwrap().value, b"2");
    assert_eq!(kv.list(&[]).await.unwrap().len(), 2);
    assert_eq!(heads_asked(&model, asked), (0, 0));
    assert_eq!(model.strays(), Vec::<String>::new());
}

#[tokio::test]
async fn a_branch_or_a_commit_github_does_not_find_yet_is_taken_as_before_the_write() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository.clone());
    let key = at("a");
    let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap();
    assert!(
        other(&model, repository)
            .delete_if(&key, made)
            .await
            .unwrap()
    );
    // The file, and the branch not found.
    model.failing(Failing::Pass);
    model.failing(Failing::Answer(404, NOT_FOUND, &[]));
    assert_eq!(kv.get(&key).await.unwrap().unwrap().value, b"1");
    // The file, the branch, and the comparison not found.
    model.failing(Failing::Pass);
    model.failing(Failing::Pass);
    model.failing(Failing::Answer(404, NOT_FOUND, &[]));
    assert_eq!(kv.get(&key).await.unwrap().unwrap().value, b"1");
    assert_eq!(kv.get(&key).await.unwrap(), None);
    assert_eq!(model.strays(), Vec::<String>::new());
}

#[tokio::test]
async fn a_read_answered_before_the_write_its_head_holds_is_read_at_that_head() {
    for reader in ["get", "listing", "parts", "foreign", "unanswered"] {
        let repository = repository(Forge::GitHub, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap();
        if reader == "foreign" {
            model.put("state/kv/_a/value", b"by hand");
        }
        // The file, or the tree, as GitHub answered before the write, and
        // the branch read after it at a head that holds it.
        model.failing(Failing::Answer(404, NOT_FOUND, &[]));
        match reader {
            "get" => assert_eq!(kv.get(&at("a")).await.unwrap().unwrap().value, b"1"),
            "listing" => {
                let listing = kv.listing(&[]).await.unwrap();
                assert_eq!(listing.pairs.len(), 1);
                assert_eq!(listing.pairs[0].value, b"1");
            }
            "parts" => assert_eq!(kv.parts(&[]).await.unwrap(), ["a"]),
            "foreign" => {
                let listing = kv.listing(&[]).await.unwrap();
                assert_eq!(listing.pairs, Vec::<Pair>::new());
                assert_eq!(listing.passed, [at("a")]);
            }
            _ => {
                // The branch, the comparison, and the file at the head.
                model.failing(Failing::Pass);
                model.failing(Failing::Pass);
                model.failing(Failing::Answer(503, "{}", &[]));
                let refused = kv.listing(&[]).await.unwrap_err();
                assert_eq!(refused.failed(), FailedKind::Unavailable);
            }
        }
        assert_eq!(model.strays(), Vec::<String>::new(), "{reader}");
    }
}

#[tokio::test]
async fn a_listing_asks_for_the_head_once_for_the_values_one_commit_made() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository);
    model.standing_still();
    let pairs: Vec<Pair> = ["a", "b", "c"]
        .into_iter()
        .map(|name| Pair {
            key: at(name),
            value: name.as_bytes().to_vec(),
        })
        .collect();
    let stamps = kv.import(pairs).await.unwrap();
    assert!(stamps.iter().all(Option::is_some));
    let asked = model.asked().len();
    assert_eq!(kv.list(&[]).await.unwrap().len(), 3);
    assert_eq!(heads_asked(&model, asked), (1, 1));
    assert_eq!(model.strays(), Vec::<String>::new());
}
