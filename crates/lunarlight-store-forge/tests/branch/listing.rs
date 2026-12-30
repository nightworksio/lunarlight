//! What a listing says of a branch another writes to, against the model of
//! the forges in `model.rs`.

use lunarlight_forge::Forge;
use lunarlight_store::{FailedKind, Kv as _, Pair};
use lunarlight_store_forge::BranchKv;
use lunarlight_testkit::FakeRandom;

use crate::model::{BRANCH, Failing, Model};
use crate::modelled::{FORGES, at, repository, store, within};

#[tokio::test]
async fn a_listing_passes_over_what_another_wrote_and_names_it() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        for name in ["a", "c"] {
            kv.set_if(&at(name), name.as_bytes().to_vec(), None)
                .await
                .unwrap();
        }
        // As text a query reads, and as bytes a file is read for.
        model.put("state/kv/_b/value", b"by hand");
        model.put("state/kv/_d/value", &[0xff, 0xfe]);
        // At no key's path, so nothing to name.
        model.put("state/kv/README.md", b"what this is");
        model.put("state/kv/_a/notes", b"by hand");
        let listing = kv.listing(&[]).await.unwrap();
        let held = |name: &str| Pair {
            key: at(name),
            value: name.as_bytes().to_vec(),
        };
        assert_eq!(listing.pairs, [held("a"), held("c")], "{forge:?}");
        assert_eq!(listing.passed, [at("b"), at("d")], "{forge:?}");
        assert_eq!(format!("{listing:?}"), "Listing { pairs: 2, passed: 2 }");
        // A list has nowhere to say so.
        let refused = kv.list(&[]).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Foreign, "{forge:?}");
        assert_eq!(kv.keys(&[]).await.unwrap().len(), 4, "{forge:?}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn a_file_longer_than_is_read_is_passed_over_and_keeps_no_other_from_being_listed() {
    for forge in FORGES {
        let repository = within(&repository(forge, 100), 100_000);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        for name in ["a", "c"] {
            kv.set_if(&at(name), b"1".to_vec(), None).await.unwrap();
        }
        let planted = vec![b'x'; 100_000];
        model.put("state/kv/_b/value", &planted);
        let listing = kv.listing(&[]).await.unwrap();
        let keys: Vec<Vec<String>> = listing.pairs.into_iter().map(|pair| pair.key).collect();
        assert_eq!(keys, [at("a"), at("c")], "{forge:?}");
        assert_eq!(listing.passed, [at("b")], "{forge:?}");
        let refused = kv.get(&at("b")).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Foreign, "{forge:?}");
        assert!(refused.reason().contains("longer than"), "{forge:?}");
        assert_eq!(
            kv.list(&[]).await.unwrap_err().failed(),
            FailedKind::Foreign
        );
        // It is written over by nothing.
        let written = kv.set_if(&at("b"), b"1".to_vec(), None).await;
        assert_eq!(written.unwrap_err().failed(), FailedKind::Foreign);
        assert_eq!(model.file("state/kv/_b/value").unwrap(), planted);
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn what_is_no_file_at_a_key_s_path_is_named_and_an_executable_one_is_read() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        for name in ["a", "b"] {
            kv.set_if(&at(name), b"1".to_vec(), None).await.unwrap();
        }
        model.put("state/kv/_l/value", b"../_a/value");
        model.mode("state/kv/_l/value", "120000");
        model.mode("state/kv/_b/value", "100755");
        let listing = kv.listing(&[]).await.unwrap();
        let keys: Vec<Vec<String>> = listing.pairs.into_iter().map(|pair| pair.key).collect();
        assert_eq!(keys, [at("a"), at("b")], "{forge:?}");
        assert_eq!(listing.passed, [at("l")], "{forge:?}");
        assert_eq!(
            kv.keys(&[]).await.unwrap(),
            [at("a"), at("b"), at("l")],
            "{forge:?}"
        );
        let refused = kv.get(&at("l")).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Foreign, "{forge:?}");
        // Below another prefix, or at the prefix itself, it is not named.
        let none = kv.listing(&at("l")).await.unwrap();
        assert_eq!((none.pairs.len(), none.passed.len()), (0, 0), "{forge:?}");
    }
}

#[tokio::test]
async fn a_listing_whose_forge_does_not_answer_a_value_is_refused_whole() {
    let repository = repository(Forge::Forgejo, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository);
    kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap();
    // The branch is answered, and its tree, whose one page says it is the
    // whole tree, and the file is not.
    for _ in 0..2 {
        model.failing(Failing::Pass);
    }
    model.failing(Failing::Answer(503, "{}", &[]));
    let refused = kv.listing(&[]).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Unavailable);
    assert_eq!(kv.listing(&[]).await.unwrap().pairs.len(), 1);
}

#[tokio::test]
async fn a_part_longer_than_a_file_s_name_is_kept_and_listed_apart_from_what_it_begins_with() {
    for (forge, lag) in [
        (Forge::GitHub, 0),
        // The branch answers as it was before any of the writes.
        (Forge::GitHub, 4),
        (Forge::GitLab, 0),
        (Forge::Forgejo, 0),
    ] {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        model.lagging(lag);
        let (short, long) = ("a".repeat(254), "a".repeat(500));
        let below = |part: &str| vec![part.to_owned(), "x".to_owned()];
        for key in [at(&short), at(&long), below(&short), below(&long)] {
            let made = kv.set_if(&key, b"1".to_vec(), None).await.unwrap();
            assert!(made.is_some(), "{forge:?}");
            assert_eq!(kv.get(&key).await.unwrap().unwrap().value, b"1");
        }
        for part in [&short, &long] {
            let keys = kv.keys(&at(part)).await.unwrap();
            assert_eq!(keys, [below(part)], "{forge:?} {}", part.len());
            assert_eq!(kv.parts(&at(part)).await.unwrap(), ["x"], "{forge:?}");
        }
        assert_eq!(kv.list(&[]).await.unwrap().len(), 4, "{forge:?}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn a_listing_below_a_key_forgets_nothing_of_the_key_itself() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    let made = store(&model, repository.clone())
        .set_if(&at("a"), b"1".to_vec(), None)
        .await
        .unwrap();
    let kv = store(&model, repository);
    let replaced = kv.set_if(&at("a"), b"2".to_vec(), made).await.unwrap();
    assert!(replaced.is_some());
    model.lagging(1);
    assert_eq!(kv.list(&at("a")).await.unwrap(), Vec::new());
    // The branch still answers the file as it was before the write.
    assert_eq!(kv.get(&at("a")).await.unwrap().unwrap().value, b"2");
}

#[tokio::test]
async fn the_parts_of_one_level_are_read_with_no_level_below() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let key =
            |parts: &[&str]| -> Vec<String> { parts.iter().map(|&part| part.to_owned()).collect() };
        let (fits, exact, long) = ("b".repeat(251), "a".repeat(254), "a".repeat(500));
        for parts in [
            &["jobs", "Nightly"][..],
            &["jobs", "deep", "er"],
            &["jobs", &fits],
            &["long", &exact],
            &["long", &long],
            &["only", &long],
            &["under", &exact, "x"],
        ] {
            kv.set_if(&key(parts), b"1".to_vec(), None).await.unwrap();
        }
        model.put("state/kv/README.md", b"what this is");
        model.put("state/kv/_jobs/notes/a", b"by hand");
        model.put("state/kv/_jobs/_A/value", b"by hand");
        assert_eq!(
            kv.parts(&[]).await.unwrap(),
            ["jobs", "long", "only", "under"],
            "{forge:?}"
        );
        let asked = model.asked().len();
        assert_eq!(
            kv.parts(&at("jobs")).await.unwrap(),
            ["Nightly", fits.as_str(), "deep"],
            "{forge:?}"
        );
        // GitLab's and Forgejo's are listed at the commit the branch is at,
        // and Forgejo's one page says it is the whole level.
        let requests = match forge {
            Forge::GitHub => 1,
            Forge::GitLab | Forge::Forgejo => 2,
        };
        assert_eq!(model.asked().len() - asked, requests, "{forge:?}");
        assert_eq!(kv.parts(&at("long")).await.unwrap(), [&*exact, &long]);
        assert_eq!(kv.parts(&at("only")).await.unwrap(), [&*long]);
        assert_eq!(kv.parts(&at("under")).await.unwrap(), [&*exact]);
        assert_eq!(
            kv.parts(&at("none")).await.unwrap(),
            Vec::<String>::new(),
            "{forge:?}"
        );
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn the_parts_of_a_level_on_github_are_as_the_store_left_them() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository.clone());
    let key = |one: &str, other: &str| vec![one.to_owned(), other.to_owned()];
    let mut stamps = Vec::new();
    for key in [key("a", "1"), key("b", "1"), key("b", "2"), at("c")] {
        stamps.push(kv.set_if(&key, b"1".to_vec(), None).await.unwrap().unwrap());
    }
    model.put("state/kv/_d/value", b"by hand");
    kv.set_if(&key("d", "1"), b"1".to_vec(), None)
        .await
        .unwrap();
    // Answered as before all of them, each part is there.
    model.lagging(6);
    assert_eq!(kv.parts(&[]).await.unwrap(), ["a", "b", "c", "d"]);
    assert_eq!(kv.parts(&at("b")).await.unwrap(), ["1", "2"]);
    // `c` holds a value, and nothing comes after it.
    assert_eq!(kv.parts(&at("c")).await.unwrap(), Vec::<String>::new());
    // Removed, and answered as before each was: `a` and `c` held nothing
    // else, `b` holds another key, and `d` what another wrote.
    let gone = stamps.remove(1);
    assert!(kv.delete_if(&key("b", "1"), gone).await.unwrap());
    let gone = stamps.remove(0);
    assert!(kv.delete_if(&key("a", "1"), gone).await.unwrap());
    let gone = stamps.remove(1);
    assert!(kv.delete_if(&at("c"), gone).await.unwrap());
    let theirs = kv.get(&key("d", "1")).await.unwrap().unwrap();
    let gone = theirs.versionstamp;
    assert!(kv.delete_if(&key("d", "1"), gone).await.unwrap());
    model.lagging(4);
    assert_eq!(kv.parts(&[]).await.unwrap(), ["b", "d"]);
    assert_eq!(kv.parts(&at("b")).await.unwrap(), ["2"]);
    model.lagging(0);
    assert_eq!(kv.parts(&[]).await.unwrap(), ["b", "d"]);
    // A key another made and, after this store's write, removed.
    let other = BranchKv::new(repository, BRANCH, &model, FakeRandom::seeded(9))
        .unwrap()
        .below("state/kv")
        .unwrap();
    let theirs = other.set_if(&at("e"), b"1".to_vec(), None).await.unwrap();
    let ours = kv.set_if(&at("e"), b"2".to_vec(), theirs).await.unwrap();
    assert!(other.delete_if(&at("e"), ours.unwrap()).await.unwrap());
    assert_eq!(kv.parts(&[]).await.unwrap(), ["b", "d"]);
    assert_eq!(model.strays(), Vec::<String>::new());
}

#[tokio::test]
async fn a_store_whose_branch_is_not_there_holds_no_key_and_no_part() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository).branchless();
        let kv = store(&model, repository);
        let keys = kv.keys(&[]).await.unwrap();
        assert_eq!(keys, Vec::<Vec<String>>::new(), "{forge:?}");
        let parts = kv.parts(&[]).await.unwrap();
        assert_eq!(parts, Vec::<String>::new(), "{forge:?}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn a_level_longer_than_is_read_is_refused() {
    let api = repository(Forge::GitLab, 2).api().clone();
    let limited = api.limits(lunarlight_forge::Limits::default().page(2).items(3));
    let repository = limited.repository("acme/app").unwrap();
    let model = Model::new(&repository);
    let kv = store(&model, repository);
    for name in ["a", "b", "c"] {
        kv.set_if(&at(name), b"1".to_vec(), None).await.unwrap();
    }
    // Three entries of the directory, though its tree is nine.
    assert_eq!(kv.parts(&[]).await.unwrap(), ["a", "b", "c"]);
    assert!(kv.keys(&[]).await.is_err());
    kv.set_if(&at("d"), b"1".to_vec(), None).await.unwrap();
    let refused = kv.parts(&[]).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert!(refused.reason().contains("longer than is read"));
}

#[tokio::test]
async fn a_tree_forgejo_does_not_read_is_empty_only_where_it_is_not_there() {
    let repository = repository(Forge::Forgejo, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository);
    let empty = Vec::<Vec<String>>::new();
    // Neither `state/kv` nor `state` is there, and then `state` alone is.
    assert_eq!(kv.keys(&[]).await.unwrap(), empty);
    model.put("README.md", b"what this is");
    assert_eq!(kv.keys(&[]).await.unwrap(), empty);
    model.put("state/other", b"by hand");
    assert_eq!(kv.keys(&[]).await.unwrap(), empty);
    assert_eq!(kv.parts(&[]).await.unwrap(), Vec::<String>::new());
    kv.set_if(&at("a"), b"1".to_vec(), None).await.unwrap();
    assert_eq!(kv.keys(&at("none")).await.unwrap(), empty);
    // The directory is there, so what was not read is no empty store.
    let unread = || Failing::Answer(400, r#"{"message":"sha not found"}"#, &[]);
    model.failing(Failing::Pass);
    model.failing(unread());
    let refused = kv.keys(&[]).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert!(refused.reason().contains("400"), "{}", refused.reason());
    model.failing(Failing::Pass);
    model.failing(unread());
    let refused = kv.parts(&[]).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    // Nor where nothing above it is read, or nothing is answered of it.
    model.failing(Failing::Pass);
    for _ in 0..3 {
        model.failing(unread());
    }
    assert!(kv.keys(&[]).await.is_err());
    model.failing(Failing::Pass);
    model.failing(unread());
    model.failing(Failing::Answer(503, "{}", &[]));
    let away = kv.keys(&[]).await.unwrap_err();
    assert_eq!(away.failed(), FailedKind::Unavailable);
    assert_eq!(kv.keys(&[]).await.unwrap(), [at("a")]);
    assert_eq!(model.strays(), Vec::<String>::new());
}

#[tokio::test]
async fn a_listing_of_many_pages_is_of_the_one_commit_it_began_at() {
    for forge in [Forge::GitLab, Forge::Forgejo] {
        let repository = repository(forge, 2);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        for name in ["a", "b", "c", "d"] {
            kv.set_if(&at(name), b"1".to_vec(), None).await.unwrap();
        }
        // Gone after the first page, which would move what follows up into
        // the pages that were read.
        model.vanishing_after_tree("state/kv/_a/value");
        let keys = kv.keys(&[]).await.unwrap();
        assert_eq!(keys, [at("a"), at("b"), at("c"), at("d")], "{forge:?}");
        assert_eq!(kv.keys(&[]).await.unwrap().len(), 3, "{forge:?}");
    }
}
