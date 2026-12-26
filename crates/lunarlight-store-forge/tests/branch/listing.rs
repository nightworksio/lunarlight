//! What a listing says of a branch another writes to, against the model of
//! the forges in `model.rs`.

use lunarlight_forge::Forge;
use lunarlight_store::{FailedKind, Kv as _, Pair};

use crate::model::{Failing, Model};
use crate::modelled::{FORGES, at, repository, store};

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
    // The tree is answered, and the file is not.
    model.failing(Failing::Pass);
    model.failing(Failing::Answer(503, "{}", &[]));
    let refused = kv.listing(&[]).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Unavailable);
    assert_eq!(kv.listing(&[]).await.unwrap().pairs.len(), 1);
}
