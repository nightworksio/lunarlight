//! Many values written at once, against the model of the forges in
//! `model.rs`.

use lunarlight_forge::{Forge, MOST_CHANGED, Revision};
use lunarlight_store::{FailedKind, Kv as _, Pair};
use lunarlight_store_forge::{Moved, Moving, NoBranch};

use crate::model::{Failing, Model};
use crate::modelled::{FORGES, at, repository, store, within};

/// As many pairs as `many`, each of a key and a value of its own.
fn pairs(many: usize) -> Vec<Pair> {
    (0..many)
        .map(|at| Pair {
            key: vec!["k".to_owned(), at.to_string()],
            value: at.to_string().into_bytes(),
        })
        .collect()
}

#[tokio::test]
async fn a_commit_of_many_values_on_github_is_two_requests() {
    let repository = repository(Forge::GitHub, 100);
    let model = Model::new(&repository);
    let kv = store(&model, repository);
    kv.import(pairs(100)).await.unwrap();
    assert_eq!(
        model.asked(),
        [
            "GET /branches/state",
            "GET /git/trees/state:state/kv/_k?recursive=1",
            "POST https://api.github.com/graphql",
            "POST https://api.github.com/graphql",
        ]
    );
    assert_eq!(model.strays(), Vec::<String>::new());
}

#[tokio::test]
async fn a_token_that_may_not_write_is_refused_after_a_few_requests() {
    // Refused by the GraphQL API's mutation, and where it answers no query.
    for refusing in [None, Some(403)] {
        let repository = repository(Forge::GitHub, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        model.refusing_graphql(refusing);
        model.read_only();
        let refused = kv.import(pairs(100)).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused, "{refusing:?}");
        assert!(!NoBranch::caused(&refused), "{refusing:?}");
        // The branch, the tree, the query and any mutation, the branch
        // again and the first blob.
        let most = if refusing.is_none() { 6 } else { 5 };
        assert_eq!(model.asked().len(), most, "{refusing:?}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{refusing:?}");
    }
}

#[tokio::test]
async fn a_move_and_an_import_read_the_tree_of_what_their_keys_share_alone() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let pair = |parts: &[&str]| Pair {
            key: parts.iter().map(|&part| part.to_owned()).collect(),
            value: b"1".to_vec(),
        };
        let held = pair(&["a", "x"]);
        kv.set_if(&held.key, b"1".to_vec(), None).await.unwrap();
        for (pairs, tree) in [
            (vec![held.clone(), pair(&["a", "y"])], "state/kv/_a"),
            // One key is read below itself, what it holds among it.
            (vec![held.clone()], "state/kv/_a/_x"),
            // One that begins the others is shared by them.
            (vec![pair(&["a", "x", "z"]), held.clone()], "state/kv/_a/_x"),
            (vec![pair(&["b"]), held.clone()], "state/kv"),
        ] {
            let trees = |model: &Model| {
                let mut asked = model.asked();
                asked.retain(|asked| asked.contains("/tree"));
                asked
            };
            let before = trees(&model).len();
            let moves = pairs.iter().cloned().map(Moving::new).collect();
            let answers = kv.moving(moves).await.unwrap();
            assert_eq!(counted(&answers).1, 1, "{forge:?} {tree}");
            let ends = match forge {
                Forge::GitHub => format!("/git/trees/state:{tree}?recursive=1"),
                Forge::Forgejo => format!(":{tree}?recursive=true&per_page=100"),
                Forge::GitLab => format!("path={}&", tree.replace('/', "%2F")),
            };
            assert!(trees(&model)[before].contains(&ends), "{forge:?} {tree}");
            // Each is there from the move, and left as it is.
            let before = trees(&model).len();
            let stamps = kv.import(pairs.clone()).await.unwrap();
            assert_eq!(stamps, vec![None; pairs.len()], "{forge:?} {tree}");
            assert!(trees(&model)[before].contains(&ends), "{forge:?} {tree}");
        }
        let asked = model.asked().len();
        assert_eq!(kv.import(Vec::new()).await.unwrap(), Vec::new());
        assert_eq!(kv.moving(Vec::new()).await.unwrap(), Vec::new());
        assert_eq!(model.asked().len(), asked, "{forge:?}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn a_move_leaves_a_key_and_an_old_file_that_became_longer_than_is_read() {
    for forge in FORGES {
        let repository = within(&repository(forge, 100), 100_000);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let moves = kept(&model, 2);
        model.put(&new_of(0), &vec![b'x'; 100_000]);
        let answers = kv.moving(moves.clone()).await.unwrap();
        assert_eq!(answers[0], Moved::Other, "{forge:?}");
        assert!(model.file(&old_of(0)).is_some(), "{forge:?}");
        // Moved, its old file written again by a program that knows no other.
        for planted in ["100644", "120000"] {
            model.put(
                &old_of(1),
                &vec![b'x'; if planted == "100644" { 100_000 } else { 4 }],
            );
            model.mode(&old_of(1), planted);
            let again = kv.moving(moves[1..].to_vec()).await.unwrap_err();
            assert_eq!(again.failed(), FailedKind::Unavailable, "{forge:?}");
            assert!(model.file(&old_of(1)).is_some(), "{forge:?}");
        }
        // One that the forge does not show is not taken for one that stands.
        let before = model.asked().len();
        kv.moving(moves[1..].to_vec()).await.unwrap_err();
        let old = old_of(1);
        let name = old.rsplit('/').next().unwrap();
        let asked = model.asked().split_off(before);
        let read = |asked: &String| asked.starts_with("GET ") && asked.contains(name);
        for _ in 0..asked.iter().position(read).unwrap() {
            model.failing(Failing::Pass);
        }
        model.failing(Failing::Answer(403, "{}", &[]));
        let refused = kv.moving(moves[1..].to_vec()).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused, "{forge:?}");
    }
}

#[tokio::test]
async fn an_import_goes_on_from_its_own_commit_while_the_branch_answers_late() {
    // Through GitHub's GraphQL API, and where the token may not use it.
    for refusing in [None, Some(403)] {
        let repository = repository(Forge::GitHub, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        model.refusing_graphql(refusing);
        model.standing_still();
        let stamps = kv.import(pairs(250)).await.unwrap();
        assert!(stamps.iter().all(Option::is_some), "{refusing:?}");
        assert_eq!(model.messages().len(), 3, "{refusing:?}");
        // The branch still answers that it holds nothing.
        assert_eq!(kv.list(&[]).await.unwrap().len(), 250, "{refusing:?}");
        let last = kv.get(&pairs(250)[249].key).await.unwrap().unwrap();
        assert_eq!(last.value, b"249");
        assert_eq!(model.strays(), Vec::<String>::new(), "{refusing:?}");
    }
}

#[tokio::test]
async fn an_import_the_forge_refuses_or_does_not_answer_is_not_tried_another_way() {
    for refused in ["conflict", "unanswered"] {
        let repository = repository(Forge::GitHub, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        if refused == "conflict" {
            model.busy(1);
        } else {
            model.ending_after(Some(0));
        }
        let error = kv.import(pairs(2)).await.unwrap_err();
        assert_eq!(error.failed(), FailedKind::Unavailable, "{refused}");
        let git = |asked: &String| asked.contains(" /git/blobs");
        assert!(!model.asked().iter().any(git), "{refused}");
        assert_eq!(model.messages(), Vec::<String>::new(), "{refused}");
        model.ending_after(None);
        assert_eq!(kv.import(pairs(2)).await.unwrap().len(), 2, "{refused}");
        assert_eq!(kv.get(&at("k")).await.unwrap(), None);
    }
}

/// The file an application kept the record `at` in, in a form of its own.
fn old_of(at: usize) -> String {
    format!("records/{at}.json")
}

/// The file the store keeps the record `at` in.
fn new_of(at: usize) -> String {
    format!("state/kv/_k/_{at}/value")
}

/// Puts `many` records on the branch as an application kept them, and
/// answers the move of each, read as it was put.
fn kept(model: &Model, many: usize) -> Vec<Moving> {
    pairs(many)
        .into_iter()
        .enumerate()
        .map(|(at, pair)| {
            model.put(&old_of(at), &pair.value);
            moving(model, pair, &old_of(at))
        })
        .collect()
}

/// The move of `pair`, kept in the file at `old` as it is on the branch.
fn moving(model: &Model, pair: Pair, old: &str) -> Moving {
    let revision = model.revision(old).unwrap();
    Moving::new(pair).kept_in(old, Revision::new(revision))
}

/// How many of `answers` were made, and how many were there.
fn counted(answers: &[Moved]) -> (usize, usize) {
    let made = answers.iter().filter(|one| matches!(one, Moved::Made(_)));
    let same = answers.iter().filter(|one| matches!(one, Moved::Same(_)));
    (made.count(), same.count())
}

#[tokio::test]
async fn a_move_leaves_each_value_in_the_store_and_its_old_file_gone() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository).message("Move").unwrap();
        model.put("README.md", b"what this is");
        let moves = kept(&model, 120);
        // From here GitHub answers the branch as it was before the move.
        if forge == Forge::GitHub {
            model.standing_still();
        }
        let commits = model.messages().len();
        let answers = kv.moving(moves).await.unwrap();
        assert_eq!(counted(&answers), (120, 0), "{forge:?}");
        // A value and its old file, and on GitLab its mark.
        let made = if forge == Forge::GitLab { 4 } else { 3 };
        assert_eq!(model.messages()[commits..], vec!["Move"; made], "{forge:?}");
        for (at, answer) in answers.iter().enumerate() {
            assert_eq!(model.file(&old_of(at)), None, "{forge:?} {at}");
            let key = vec!["k".to_owned(), at.to_string()];
            let held = kv.get(&key).await.unwrap().unwrap();
            assert_eq!(held.value, at.to_string().into_bytes());
            assert_eq!(*answer, Moved::Made(held.versionstamp), "{forge:?} {at}");
        }
        assert_eq!(kv.list(&[]).await.unwrap().len(), 120, "{forge:?}");
        assert!(model.file("README.md").is_some());
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn a_move_that_stops_between_two_commits_loses_nothing_and_is_finished() {
    for (forge, late) in [
        (Forge::GitHub, false),
        (Forge::GitHub, true),
        (Forge::GitLab, false),
        (Forge::Forgejo, false),
    ] {
        // Finished by the process that began it, from what it had read, and
        // by the next one, from the files that are left.
        for again in [true, false] {
            let repository = repository(forge, 100);
            let model = Model::new(&repository);
            let kv = store(&model, repository.clone());
            let moves = kept(&model, 80);
            if late {
                model.standing_still();
            }
            model.ending_after(Some(1));
            let error = kv.moving(moves.clone()).await.unwrap_err();
            assert_eq!(error.failed(), FailedKind::Unavailable, "{forge:?}");
            model.ending_after(None);
            let whole = if forge == Forge::GitLab { 33 } else { 50 };
            let standing = |at: usize| {
                let (old, new) = (model.file(&old_of(at)), model.file(&new_of(at)));
                (old.is_some(), new.is_some())
            };
            for at in 0..80 {
                assert_eq!(standing(at), (at >= whole, at < whole), "{forge:?} {at}");
            }
            let answers = if again {
                kv.moving(moves).await.unwrap()
            } else {
                model.lagging(0);
                let left = moves.into_iter().skip(whole).collect();
                store(&model, repository).moving(left).await.unwrap()
            };
            let same = if again { whole } else { 0 };
            assert_eq!(counted(&answers), (80 - whole, same), "{forge:?}");
            for at in 0..80 {
                assert_eq!(standing(at), (false, true), "{forge:?} {at}");
            }
            assert_eq!(kv.list(&[]).await.unwrap().len(), 80, "{forge:?}");
            assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
        }
    }
}

#[tokio::test]
async fn a_key_that_holds_another_value_is_left_with_its_old_file_until_the_caller_says() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let pair = |name: &str, value: &str| Pair {
            key: at(name),
            value: value.as_bytes().to_vec(),
        };
        let same = kv.set_if(&at("same"), b"1".to_vec(), None).await.unwrap();
        let other = kv.set_if(&at("other"), b"1".to_vec(), None).await.unwrap();
        model.put("state/kv/_foreign/value", b"by hand");
        model.put("state/kv/_link/value", b"../_same/value");
        model.mode("state/kv/_link/value", "120000");
        for old in ["same", "other", "foreign", "link", "free"] {
            model.put(old, b"2");
        }
        let moves = vec![
            moving(&model, pair("same", "1"), "same"),
            moving(&model, pair("other", "2"), "other"),
            moving(&model, pair("foreign", "2"), "foreign"),
            moving(&model, pair("link", "2"), "link"),
            moving(&model, pair("free", "2"), "free"),
            Moving::new(pair("fresh", "3")),
        ];
        let answers = kv.moving(moves).await.unwrap();
        assert_eq!(answers[0], Moved::Same(same.unwrap()), "{forge:?}");
        assert_eq!(answers[1..4], vec![Moved::Other; 3], "{forge:?}");
        assert_eq!(counted(&answers[4..]), (2, 0), "{forge:?}");
        let there = |path: &str| model.file(path).is_some();
        assert_eq!(
            ["same", "other", "foreign", "link", "free"].map(there),
            [false, true, true, true, false],
            "{forge:?}"
        );
        assert_eq!(kv.get(&at("other")).await.unwrap().unwrap().value, b"1");
        assert_eq!(kv.get(&at("fresh")).await.unwrap().unwrap().value, b"3");
        assert_eq!(
            model.file("state/kv/_foreign/value").unwrap(),
            b"by hand",
            "{forge:?}"
        );
        // The store's value stands: it is moved over the old file.
        let keep = vec![moving(&model, pair("other", "1"), "other")];
        let answers = kv.moving(keep).await.unwrap();
        assert_eq!(answers, [Moved::Same(other.unwrap())], "{forge:?}");
        assert!(!there("other"), "{forge:?}");
        // One whose old file is gone too asks for no commit.
        let commits = model.messages().len();
        let done = Moving::new(pair("other", "1")).kept_in("other", Revision::new("r"));
        assert_eq!(counted(&kv.moving(vec![done]).await.unwrap()), (0, 1));
        assert_eq!(model.messages().len(), commits, "{forge:?}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn a_key_whose_value_is_removed_as_the_move_looks_is_free_to_move_to() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let moves = kept(&model, 1);
        let key = moves[0].pair.key.clone();
        kv.set_if(&key, b"another".to_vec(), None).await.unwrap();
        // The tree lists the value, and it is gone once it is read.
        model.vanishing_after_tree(&new_of(0));
        let answers = kv.moving(moves).await.unwrap();
        assert_eq!(counted(&answers), (1, 0), "{forge:?}");
        assert_eq!(kv.get(&key).await.unwrap().unwrap().value, b"0");
        assert_eq!(model.file(&old_of(0)), None, "{forge:?}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge:?}");
    }
}

#[tokio::test]
async fn an_old_file_written_since_it_was_read_refuses_the_move_and_is_kept() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let moves = kept(&model, 2);
        model.put(&old_of(1), b"written since");
        let error = kv.moving(moves).await.unwrap_err();
        assert_eq!(error.failed(), FailedKind::Unavailable, "{forge:?}");
        assert!(error.reason().contains("run again"), "{}", error.reason());
        // One commit of both, so neither was moved.
        assert_eq!(model.file(&old_of(0)).unwrap(), b"0", "{forge:?}");
        assert_eq!(model.file(&old_of(1)).unwrap(), b"written since");
        assert_eq!(kv.keys(&[]).await.unwrap(), Vec::<Vec<String>>::new());
    }
}

#[tokio::test]
async fn of_two_moves_at_once_each_value_is_moved_by_one() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let one = store(&model, repository.clone());
        let two = store(&model, repository);
        let moves = kept(&model, 3);
        let (first, second) = tokio::join!(one.moving(moves.clone()), two.moving(moves.clone()));
        assert_ne!(first.is_err(), second.is_err(), "{forge:?}");
        let answers = two.moving(moves).await.unwrap();
        assert_eq!(counted(&answers), (0, 3), "{forge:?}");
        assert_eq!(two.list(&[]).await.unwrap().len(), 3, "{forge:?}");
        for at in 0..3 {
            assert_eq!(model.file(&old_of(at)), None, "{forge:?}");
        }
    }
}

#[tokio::test]
async fn a_move_no_commit_can_make_whole_is_refused_before_anything_is_asked() {
    let github = repository(Forge::GitHub, 100);
    let model = Model::new(&github);
    let kv = store(&model, github);
    let one = |name: &str, old: &[&str]| {
        let pair = Pair {
            key: at(name),
            value: b"1".to_vec(),
        };
        old.iter().fold(Moving::new(pair), |moving, path| {
            moving.kept_in(path, Revision::new("r"))
        })
    };
    let no_key = Moving::new(Pair {
        key: Vec::new(),
        value: Vec::new(),
    });
    for (moves, reason) in [
        (vec![no_key], "at least one part"),
        (vec![one("a", &[]), one("a", &[])], "moved to twice"),
        (vec![one("a", &["o"]), one("b", &["o"])], "given twice"),
        (vec![one("a", &["o", "o"])], "given twice"),
        (vec![one("a", &["/o"])], "path"),
        (vec![one("a", &["state"])], "keeps for its own"),
        (vec![one("a", &["state/kv/_a/value"])], "keeps for its own"),
    ] {
        let refused = kv.moving(moves).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused, "{reason}");
        assert!(refused.reason().contains(reason), "{}", refused.reason());
    }
    assert_eq!(model.asked(), Vec::<String>::new());
    assert_eq!(kv.moving(Vec::new()).await.unwrap(), Vec::new());
}

#[tokio::test]
async fn a_value_and_its_old_files_are_as_many_as_a_commit_takes() {
    for forge in FORGES {
        let repository = repository(forge, 100);
        let model = Model::new(&repository);
        let kv = store(&model, repository);
        let most = MOST_CHANGED - if forge == Forge::GitLab { 2 } else { 1 };
        let whole = |many: usize| {
            let pair = Pair {
                key: at("a"),
                value: b"1".to_vec(),
            };
            (0..many).fold(Moving::new(pair), |moving, at| {
                let revision = model.revision(&old_of(at)).unwrap();
                moving.kept_in(&old_of(at), Revision::new(revision))
            })
        };
        kept(&model, most + 1);
        let refused = kv.moving(vec![whole(most + 1)]).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused, "{forge:?}");
        assert!(refused.reason().contains("100 files"), "{forge:?}");
        let commits = model.messages().len();
        let answers = kv.moving(vec![whole(most)]).await.unwrap();
        assert_eq!(counted(&answers), (1, 0), "{forge:?}");
        assert_eq!(model.messages().len() - commits, 1, "{forge:?}");
        assert_eq!(model.file(&old_of(most - 1)), None, "{forge:?}");
        assert!(model.file(&old_of(most)).is_some(), "{forge:?}");
    }
}

#[test]
fn a_move_is_printed_with_neither_its_key_nor_its_files() {
    let pair = Pair {
        key: at("hunter2"),
        value: b"hunter2".to_vec(),
    };
    let printed = format!(
        "{:?}",
        Moving::new(pair).kept_in("state/hunter2.json", Revision::new("r"))
    );
    assert!(!printed.contains("hunter2"), "{printed}");
    assert!(printed.contains("old: 1"), "{printed}");
}
