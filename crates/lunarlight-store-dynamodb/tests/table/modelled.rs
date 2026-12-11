//! The store against the model of DynamoDB in `model.rs`.

use lunarlight_rand::SystemRandom;
use lunarlight_secret::Secret;
use lunarlight_store::{FailedKind, Kv as _, StoreError};
use lunarlight_store_dynamodb::{Condition, Credentials, DynamoDb, Layout, Table};
use lunarlight_testkit::FakeClock;
use lunarlight_testkit::conformance::{kv_conformance, lease_conformance};

use crate::model::Model;

fn credentials(secret: &str) -> Credentials {
    Credentials::new(Secret::new("the id"), Secret::new(secret))
        .with_session_token(Secret::new("the token"))
}

/// The model of the table `notes` in `region`, at `url`, which takes what the
/// credentials sign.
fn model(url: &str, region: &str) -> Model {
    Model::new(
        url,
        "notes",
        credentials("the secret"),
        region,
        FakeClock::default(),
    )
}

/// The store of `notes` in `region`, at `endpoint` where it is given, which
/// signs with `secret`.
fn store<'m>(
    model: &'m Model,
    region: &str,
    endpoint: Option<&str>,
    secret: &str,
) -> DynamoDb<&'m Model, FakeClock, SystemRandom> {
    let table = Table {
        name: "notes".to_owned(),
        region: region.to_owned(),
        endpoint: endpoint.map(str::to_owned),
    };
    let clock = FakeClock::default();
    DynamoDb::new(table, credentials(secret), model, clock, SystemRandom).unwrap()
}

fn key(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|&part| part.to_owned()).collect()
}

#[tokio::test]
async fn a_table_passes_the_suite_with_every_request_signed() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1").paged(2);
    let kv = store(&model, "eu-west-1", None, "the secret");
    kv_conformance().run(&kv).await.unwrap();
    lease_conformance().run(&kv).await.unwrap();
    let (requests, unsigned) = model.asked();
    assert!(requests > 50, "{requests}");
    assert_eq!(unsigned, 0);
}

/// A layout whose names DynamoDB reserves, so each is written as a placeholder,
/// with a versionstamp of an epoch and a count.
pub fn counted() -> Layout {
    Layout {
        partition: "part".to_owned(),
        sort: "name".to_owned(),
        value: "data".to_owned(),
        condition: Condition::Counted {
            epoch: "epoch".to_owned(),
            count: "count".to_owned(),
        },
    }
}

#[tokio::test]
async fn a_table_in_another_layout_passes_the_suite() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1").paged(2).keyed("part", "name");
    let kv = store(&model, "eu-west-1", None, "the secret");
    let kv = kv.laid_out(counted()).unwrap();
    kv_conformance().run(&kv).await.unwrap();
    lease_conformance().run(&kv).await.unwrap();
    let made = kv.set_if(&key(&["a"]), vec![1], None).await.unwrap();
    let made = made.unwrap();
    let (epoch, count) = made.0.rsplit_once('.').unwrap();
    assert_eq!((epoch.len(), count), (32, "1"));
    let epoch = epoch.to_owned();
    let again = kv.set_if(&key(&["a"]), vec![2], Some(made)).await.unwrap();
    assert_eq!(again.unwrap().0, format!("{epoch}.2"));
    let (_, unsigned) = model.asked();
    assert_eq!(unsigned, 0);
}

#[tokio::test]
async fn a_table_in_another_partition_or_behind_a_path_is_reached_and_signed_for() {
    for (url, region, endpoint) in [
        (
            "https://dynamodb.cn-north-1.amazonaws.com.cn/",
            "cn-north-1",
            None,
        ),
        (
            "https://dynamodb.us-isob-east-1.sc2s.sgov.gov/",
            "us-isob-east-1",
            None,
        ),
        (
            "http://localhost:4566/aws/",
            "eu-west-1",
            Some("http://localhost:4566/aws"),
        ),
        (
            "http://[::1]:8000/",
            "eu-west-1",
            Some("http://[::1]:8000/"),
        ),
    ] {
        let model = model(url, region);
        let kv = store(&model, region, endpoint, "the secret");
        let made = kv.set_if(&key(&["a"]), vec![1], None).await.unwrap();
        let read = kv.get(&key(&["a"])).await.unwrap().unwrap();
        assert_eq!(Some(read.versionstamp), made, "{url}");
        assert_eq!(model.asked(), (2, 0), "{url}");
    }
}

#[tokio::test]
async fn a_list_is_read_page_by_page_whichever_way_it_is_read() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1").paged(2);
    let kv = store(&model, "eu-west-1", None, "the secret");
    for name in ["a", "b", "c", "d", "e"] {
        kv.set_if(&key(&["notes", name]), vec![], None)
            .await
            .unwrap();
    }
    kv.set_if(&key(&["other"]), vec![], None).await.unwrap();
    let before = model.asked().0;
    let under = kv.list(&key(&["notes"])).await.unwrap();
    let names: Vec<&str> = under.iter().map(|pair| pair.key[1].as_str()).collect();
    assert_eq!(names, ["a", "b", "c", "d", "e"]);
    assert_eq!(model.asked().0 - before, 3, "five items in pages of two");
    let all = kv.list(&[]).await.unwrap();
    assert_eq!(all.len(), 6);
    assert_eq!(model.items(), 6);
}

#[tokio::test]
async fn a_value_larger_than_an_item_holds_is_refused() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1");
    let kv = store(&model, "eu-west-1", None, "the secret");
    let large = kv.set_if(&key(&["a"]), vec![0; 400 * 1024], None).await;
    let refused = StoreError::refused("DynamoDB answered 400 ValidationException");
    assert_eq!(large, Err(refused));
    let fits = kv.set_if(&key(&["a"]), vec![0; 399 * 1024], None).await;
    assert!(fits.unwrap().is_some());
}

#[tokio::test]
async fn a_request_signed_with_another_key_is_refused() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1");
    let kv = store(&model, "eu-west-1", None, "another secret");
    let refused = kv.get(&key(&["a"])).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert_eq!(
        refused.reason(),
        "DynamoDB answered 400 InvalidSignatureException"
    );
    assert_eq!(model.asked(), (1, 1));
    let elsewhere = store(&model, "eu-west-2", Some(url), "the secret");
    assert!(elsewhere.get(&key(&["a"])).await.is_err());
    assert_eq!(model.asked(), (2, 2), "the region is signed");
}

#[tokio::test]
async fn what_the_table_says_went_wrong_is_told_by_its_name_alone() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1");
    let kv = store(&model, "eu-west-1", None, "the secret");
    for (action, status, kind, failed) in [
        (
            "GetItem",
            400,
            "ResourceNotFoundException",
            FailedKind::Refused,
        ),
        ("GetItem", 400, "AccessDeniedException", FailedKind::Refused),
        (
            "GetItem",
            400,
            "ThrottlingException",
            FailedKind::Unavailable,
        ),
        (
            "GetItem",
            500,
            "InternalServerError",
            FailedKind::Unavailable,
        ),
        (
            "PutItem",
            400,
            "ProvisionedThroughputExceededException",
            FailedKind::Unavailable,
        ),
        (
            "DeleteItem",
            503,
            "ServiceUnavailable",
            FailedKind::Unavailable,
        ),
        (
            "Query",
            400,
            "RequestLimitExceeded",
            FailedKind::Unavailable,
        ),
    ] {
        model.failing(Some((action, status, kind)));
        let answered = match action {
            "GetItem" => kv.get(&key(&["a"])).await.map(drop),
            "PutItem" => kv.set_if(&key(&["a"]), vec![], None).await.map(drop),
            "DeleteItem" => {
                let stamp = lunarlight_store::Versionstamp("s".to_owned());
                kv.delete_if(&key(&["a"]), stamp).await.map(drop)
            }
            _ => kv.list(&key(&["a"])).await.map(drop),
        };
        let error = answered.unwrap_err();
        assert_eq!(error.failed(), failed, "{kind}");
        let said = format!("DynamoDB answered {status} {kind}");
        assert_eq!(error.reason(), said);
        assert!(!error.to_string().contains("token"), "{error}");
    }
    model.failing(None);
    assert_eq!(kv.get(&key(&["a"])).await, Ok(None));
}

#[tokio::test]
async fn a_table_by_another_name_is_not_found() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = Model::new(
        url,
        "other",
        credentials("the secret"),
        "eu-west-1",
        FakeClock::default(),
    );
    let kv = store(&model, "eu-west-1", None, "the secret");
    let missing = kv.get(&key(&["a"])).await.unwrap_err();
    assert_eq!(
        missing.reason(),
        "DynamoDB answered 400 ResourceNotFoundException"
    );
}
