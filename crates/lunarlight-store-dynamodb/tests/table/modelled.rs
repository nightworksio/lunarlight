//! The store against the model of DynamoDB in `model.rs`.

use lunarlight_rand::{SystemRandom, Undrawn};
use lunarlight_secret::Secret;
use lunarlight_store::{Cursor, FailedKind, Kv as _, MOST_KEY_BYTES, PageSize, Together, Write};
use lunarlight_store_dynamodb::{Credentials, DynamoDbKv, Table};
use lunarlight_testkit::conformance::{
    kv_conformance, lease_conformance, limit_conformance, reads_a_longer_key, reads_a_page_alone,
};
use lunarlight_testkit::{StoppedClock, key};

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
        StoppedClock::default(),
    )
}

/// The store of `notes` in `region`, at `endpoint` where it is given, which
/// signs with `secret`.
fn store<'m>(
    model: &'m Model,
    region: &str,
    endpoint: Option<&str>,
    secret: &str,
) -> DynamoDbKv<&'m Model, StoppedClock, SystemRandom> {
    let table = Table {
        name: "notes".to_owned(),
        region: region.to_owned(),
        endpoint: endpoint.map(str::to_owned),
    };
    let clock = StoppedClock::default();
    DynamoDbKv::one_region_or_mrsc(table, credentials(secret), model, clock, SystemRandom).unwrap()
}

#[tokio::test]
async fn a_table_passes_the_suite_with_every_request_signed() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1").paged(2);
    let kv = store(&model, "eu-west-1", None, "the secret");
    kv_conformance().run(&kv).await.unwrap();
    lease_conformance().run(&kv).await.unwrap();
    limit_conformance().run(&kv).await.unwrap();
    let (requests, unsigned) = model.asked();
    assert!(requests > 50, "{requests}");
    assert_eq!(unsigned, 0);
}

/// The store of `notes` in `eu-west-1`, made with `nonce` and so drawing
/// nothing.
fn nonced<'m>(model: &'m Model, nonce: &str) -> DynamoDbKv<&'m Model, StoppedClock, Undrawn> {
    let table = Table {
        name: "notes".to_owned(),
        region: "eu-west-1".to_owned(),
        endpoint: None,
    };
    let (credentials, clock) = (credentials("the secret"), StoppedClock::default());
    DynamoDbKv::one_region_or_mrsc(table, credentials, model, clock, Undrawn)
        .and_then(|kv| kv.with_nonce(nonce))
        .unwrap()
}

#[tokio::test]
async fn a_table_passes_the_suite_from_a_store_given_a_nonce() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1").paged(2);
    let kv = nonced(&model, "run-1");
    kv_conformance().run(&kv).await.unwrap();
    lease_conformance().run(&kv).await.unwrap();
    limit_conformance().run(&kv).await.unwrap();
    assert_eq!(model.asked().1, 0);
}

#[tokio::test]
async fn stores_given_other_nonces_and_one_that_draws_write_one_table_alike() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1");
    let (first, second) = (nonced(&model, "first"), nonced(&model, "second"));
    let drawing = store(&model, "eu-west-1", None, "the secret");
    let a = key(&["a"]);
    let made = first.set_if(&a, vec![1], None).await.unwrap().unwrap();
    assert_eq!(made.0, "first-0");
    let read = second.get(&a).await.unwrap().unwrap().versionstamp;
    let changed = second.set_if(&a, vec![2], Some(read)).await.unwrap();
    assert_eq!(changed.map(|stamp| stamp.0), Some("second-0".to_owned()));
    // What the first read is gone, so its write lands nowhere.
    assert_eq!(first.set_if(&a, vec![3], Some(made)).await, Ok(None));
    let read = drawing.get(&a).await.unwrap().unwrap();
    assert_eq!(read.value, [2]);
    let drawn = drawing.set_if(&a, vec![4], Some(read.versionstamp)).await;
    let drawn = drawn.unwrap().unwrap();
    assert!(!drawn.0.contains('-'), "{drawn:?}");
    assert_eq!(second.delete_if(&a, drawn).await, Ok(true));
}

/// Why every host names one region. Two regions of one table whose regions lag,
/// each before the other's write reached it: both writers are told that they came
/// first, so nothing that is decided by such a write is kept there.
#[tokio::test]
async fn a_table_whose_regions_lag_lets_a_writer_through_in_each() {
    for region in ["eu-west-1", "us-east-1"] {
        let model = model(&format!("https://dynamodb.{region}.amazonaws.com/"), region);
        let table = Table {
            name: "notes".to_owned(),
            region: region.to_owned(),
            endpoint: None,
        };
        let (credentials, clock) = (credentials("the secret"), StoppedClock::default());
        let kv = DynamoDbKv::one_region_or_mrsc(table, credentials, &model, clock, SystemRandom);
        let taken = kv.unwrap().set_if(&key(&["lease"]), vec![1], None).await;
        assert!(taken.unwrap().is_some(), "{region}");
    }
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

/// A table in one region takes a transaction, and the store over it is
/// held to every batch the suite writes; over one that may be of several
/// regions it writes nothing together, and the suite holds it to that.
#[tokio::test]
async fn a_store_in_one_region_writes_keys_together_in_one_transaction() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1");
    let kv = store(&model, "eu-west-1", None, "the secret").in_one_region();
    assert_eq!(kv.together(), 100);
    kv_conformance().run(&kv).await.unwrap();
    let anywhere = store(&model, "eu-west-1", None, "the secret");
    assert_eq!(anywhere.together(), 0);
    let made = |name: &str| Write::Set {
        key: key(&["notes", name]),
        value: b"made".to_vec(),
        expected: None,
    };
    let before = model.asked().0;
    let refused = anywhere.write_together(vec![made("a")]).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert_eq!(
        model.asked().0,
        before,
        "a store that writes nothing together asked"
    );
    let written = kv.write_together(vec![made("a"), made("b")]).await.unwrap();
    assert!(matches!(written, Together::Written(ref stamps) if stamps.len() == 2));
    assert_eq!(model.asked().0 - before, 1, "a batch is one request");
}

/// A transaction DynamoDB cancels for a reason that says to ask again is
/// unavailable, and one it cancels for any other is refused; neither writes.
#[tokio::test]
async fn a_transaction_dynamodb_did_not_make_is_answered_by_why() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1");
    let kv = store(&model, "eu-west-1", None, "the secret").in_one_region();
    let batch = || {
        vec![Write::Set {
            key: key(&["notes", "a"]),
            value: b"a".to_vec(),
            expected: None,
        }]
    };
    for (kind, failed) in [
        ("TransactionConflictException", FailedKind::Unavailable),
        ("ValidationException", FailedKind::Refused),
    ] {
        model.failing(Some(("TransactWriteItems", 400, kind)));
        let error = kv.write_together(batch()).await.unwrap_err();
        assert_eq!(error.failed(), failed, "{kind}");
        assert!(!format!("{error:?}").contains("token"), "{error:?}");
    }
    model.failing(None);
    assert_eq!(model.items(), 0);
}

#[tokio::test]
async fn a_page_reads_no_more_items_than_it_may_hold() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1");
    let kv = store(&model, "eu-west-1", None, "the secret");
    reads_a_page_alone(&kv, || model.read()).await.unwrap();
}

/// A query stops at a megabyte whatever it was asked for, here at two items, so
/// a page of three holds two and goes on.
#[tokio::test]
async fn a_page_is_one_request_though_it_holds_fewer_keys_than_were_asked_for() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1").paged(2);
    let kv = store(&model, "eu-west-1", None, "the secret");
    let notes = key(&["notes"]);
    let note = |name: &str| key(&["notes", name]);
    for key in [notes.clone(), note("a"), note("b"), note("c")] {
        kv.set_if(&key, vec![], None).await.unwrap();
    }
    let before = model.asked().0;
    let three = PageSize::new(3).unwrap();
    let first = kv.page(&notes, None, three).await.unwrap();
    assert_eq!(first.keys, [note("a"), note("b")]);
    assert_eq!(first.next, Cursor::after(&notes, &note("b")).ok());
    let last = kv.page(&notes, first.next, three).await.unwrap();
    assert_eq!((last.keys, last.next), (vec![note("c")], None));
    assert_eq!(model.asked().0 - before, 2);
}

/// The order of the partitions is DynamoDB's, and a listing of the whole table
/// keeps to it from one page to the next: it goes on where it stood whatever
/// partition that is in.
#[tokio::test]
async fn the_whole_table_is_paged_in_the_order_it_is_scanned_in() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1");
    let kv = store(&model, "eu-west-1", None, "the secret");
    // As the model comes to them, by the partition read backwards.
    let scanned = [
        key(&["za"]),
        key(&["za", "1"]),
        key(&["za", "2"]),
        key(&["yb"]),
        key(&["ac", "1"]),
    ];
    for key in &scanned {
        kv.set_if(key, vec![], None).await.unwrap();
    }
    for size in 1..=6 {
        let size = PageSize::new(size).unwrap();
        let (mut paged, mut after) = (Vec::new(), None);
        loop {
            let page = kv.page(&[], after, size).await.unwrap();
            paged.extend(page.keys);
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        assert_eq!(paged, scanned, "{size:?}");
    }
}

#[tokio::test]
async fn an_item_under_a_longer_key_is_read_moved_and_deleted() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1");
    let longer = vec!["notes".to_owned(), "k".repeat(MOST_KEY_BYTES)];
    let kv = store(&model, "eu-west-1", None, "the secret");
    for kv in [
        kv.in_one_region(),
        store(&model, "eu-west-1", None, "the secret"),
    ] {
        model.lay("notes/", &format!("/{}/", longer[1]), b"left");
        reads_a_longer_key(&kv, &longer, b"left").await.unwrap();
    }
}

#[tokio::test]
async fn a_value_larger_than_an_item_holds_is_refused() {
    let url = "https://dynamodb.eu-west-1.amazonaws.com/";
    let model = model(url, "eu-west-1");
    let kv = store(&model, "eu-west-1", None, "the secret");
    let most = kv.most_value();
    let large = kv.set_if(&key(&["a"]), vec![0; most + 1], None).await;
    assert_eq!(large.unwrap_err().failed(), FailedKind::Refused);
    // The longest key and the largest value fit in an item together.
    let longest = vec!["~".repeat(255), "~".repeat(255)];
    assert_eq!(lunarlight_store::key_bytes(&longest), MOST_KEY_BYTES);
    let fits = kv.set_if(&longest, vec![0; most], None).await;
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
        StoppedClock::default(),
    );
    let kv = store(&model, "eu-west-1", None, "the secret");
    let missing = kv.get(&key(&["a"])).await.unwrap_err();
    assert_eq!(
        missing.reason(),
        "DynamoDB answered 400 ResourceNotFoundException"
    );
}
