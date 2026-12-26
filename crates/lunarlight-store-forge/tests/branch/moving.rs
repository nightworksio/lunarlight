//! Many values written at once, against the model of the forges in
//! `model.rs`.

use lunarlight_forge::Forge;
use lunarlight_store::{FailedKind, Kv as _, Pair};

use crate::model::Model;
use crate::modelled::{at, repository, store};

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
            "GET /git/trees/state:state/kv?recursive=1",
            "POST https://api.github.com/graphql",
            "POST https://api.github.com/graphql",
        ]
    );
    assert_eq!(model.strays(), Vec::<String>::new());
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
