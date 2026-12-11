use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use lunarlight_store::FailedKind;
use lunarlight_testkit::{FakeClock, FakeRandom, ScriptedHttp};

use super::*;

const URL: &str = "https://dynamodb.eu-west-1.amazonaws.com/";

/// What DynamoDB says where a condition did not hold.
const UNEXPECTED: &str = r#"{"__type": "x#ConditionalCheckFailedException"}"#;

fn table(endpoint: Option<&str>) -> Table {
    Table {
        name: "notes".to_owned(),
        region: "eu-west-1".to_owned(),
        endpoint: endpoint.map(str::to_owned),
    }
}

fn credentials() -> Credentials {
    Credentials {
        access_key_id: Secret::new("the id"),
        secret_access_key: Secret::new("the secret"),
        session_token: Some(Secret::new("the token")),
    }
}

/// The store whose requests are answered with `answers`, in order.
fn store(answers: &[(u16, Value)]) -> DynamoDb<ScriptedHttp, FakeClock, FakeRandom> {
    let http = answers
        .iter()
        .fold(ScriptedHttp::default(), |http, (status, body)| {
            let response = Response::new(*status, Headers::new(), body.to_string());
            http.answering(Method::Post, URL, response)
        });
    let random = FakeRandom::of(vec![0xab; 64]);
    DynamoDb::new(
        table(None),
        credentials(),
        http,
        FakeClock::default(),
        random,
    )
    .unwrap()
}

/// What `store` was sent: each action, and what was asked of it.
fn sent<C, R>(store: &DynamoDb<ScriptedHttp, C, R>) -> Vec<(String, Value)> {
    store.http.finish().unwrap();
    let sent = store.http.sent().into_iter().map(|request| {
        assert!(request.sealed);
        let target = request.headers.get("x-amz-target").unwrap().expose();
        let action = target
            .strip_prefix("DynamoDB_20120810.")
            .unwrap()
            .to_owned();
        let mut body: Value = serde_json::from_slice(&request.body).unwrap();
        let table = body.as_object_mut().unwrap().remove("TableName");
        assert_eq!(table, Some(json!("notes")));
        (action, body)
    });
    sent.collect()
}

fn key(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|&part| part.to_owned()).collect()
}

fn stamp(text: &str) -> Versionstamp {
    Versionstamp(text.to_owned())
}

/// Sixteen bytes of `0xab`.
const DRAWN: &str = "abababababababababababababababab";

#[tokio::test]
async fn a_value_is_read_with_its_versionstamp() {
    let item =
        json!({"pk": {"S": "a/"}, "sk": {"S": "/b/"}, "value": {"B": "AP8="}, "stamp": {"S": "s"}});
    let kv = store(&[(200, json!({"Item": item})), (200, json!({}))]);
    let found = Stamped {
        value: vec![0, 0xff],
        versionstamp: stamp("s"),
    };
    assert_eq!(kv.get(&key(&["a", "b"])).await, Ok(Some(found)));
    assert_eq!(kv.get(&key(&["a", "b"])).await, Ok(None));
    let asked = json!({"Key": {"pk": {"S": "a/"}, "sk": {"S": "/b/"}}, "ConsistentRead": true});
    let asked = ("GetItem".to_owned(), asked);
    assert_eq!(sent(&kv), [asked.clone(), asked]);
}

#[tokio::test]
async fn a_value_is_set_where_the_item_is_as_expected() {
    let unexpected = serde_json::from_str::<Value>(UNEXPECTED).unwrap();
    let kv = store(&[(200, json!({})), (200, json!({})), (400, unexpected)]);
    let a = key(&["a"]);
    assert_eq!(
        kv.set_if(&a, vec![0, 0xff], None).await,
        Ok(Some(stamp(DRAWN)))
    );
    let replaced = kv.set_if(&a, vec![], Some(stamp("s"))).await;
    assert_eq!(replaced, Ok(Some(stamp(DRAWN))));
    assert_eq!(kv.set_if(&a, vec![], None).await, Ok(None));
    let item = |value: &str| json!({"pk": {"S": "a/"}, "sk": {"S": "/"}, "value": {"B": value}, "stamp": {"S": DRAWN}});
    let absent = |item: Value| {
        json!({
            "Item": item,
            "ConditionExpression": "attribute_not_exists(#pk)",
            "ExpressionAttributeNames": {"#pk": "pk"},
        })
    };
    let asked = [
        absent(item("AP8=")),
        json!({
            "Item": item(""),
            "ConditionExpression": "#stamp = :stamp",
            "ExpressionAttributeNames": {"#stamp": "stamp"},
            "ExpressionAttributeValues": {":stamp": {"S": "s"}},
        }),
        absent(item("")),
    ];
    assert_eq!(sent(&kv), asked.map(|asked| ("PutItem".to_owned(), asked)));
}

#[tokio::test]
async fn a_key_is_deleted_where_the_item_is_as_expected() {
    let unexpected = serde_json::from_str::<Value>(UNEXPECTED).unwrap();
    let kv = store(&[(200, json!({})), (400, unexpected)]);
    let a = key(&["a"]);
    assert_eq!(kv.delete_if(&a, stamp("s")).await, Ok(true));
    assert_eq!(kv.delete_if(&a, stamp("s")).await, Ok(false));
    let asked = json!({
        "Key": {"pk": {"S": "a/"}, "sk": {"S": "/"}},
        "ConditionExpression": "#stamp = :stamp",
        "ExpressionAttributeNames": {"#stamp": "stamp"},
        "ExpressionAttributeValues": {":stamp": {"S": "s"}},
    });
    let asked = ("DeleteItem".to_owned(), asked);
    assert_eq!(sent(&kv), [asked.clone(), asked]);
}

#[tokio::test]
async fn a_prefix_is_read_page_by_page() {
    let item = |rest: &str| json!({"pk": {"S": "a/"}, "sk": {"S": rest}, "value": {"B": "AA=="}, "stamp": {"S": "s"}});
    let kv = store(&[
        (
            200,
            json!({"Items": [item("/b/"), item("/b/c/")], "LastEvaluatedKey": "last"}),
        ),
        (200, json!({"Items": [item("/b/d/")]})),
        (200, json!({"Items": [item("/")]})),
    ]);
    let pair = |parts: &[&str]| Pair {
        key: key(parts),
        value: vec![0],
    };
    let under = vec![pair(&["a", "b", "c"]), pair(&["a", "b", "d"])];
    assert_eq!(kv.list(&key(&["a", "b"])).await, Ok(under));
    assert_eq!(kv.list(&[]).await, Ok(vec![pair(&["a"])]));
    let first = json!({
        "KeyConditionExpression": "#pk = :pk AND begins_with(#sk, :sk)",
        "ExpressionAttributeNames": {"#pk": "pk", "#sk": "sk"},
        "ExpressionAttributeValues": {":pk": {"S": "a/"}, ":sk": {"S": "/b/"}},
        "ConsistentRead": true,
    });
    let mut second = first.clone();
    merge(&mut second, json!({"ExclusiveStartKey": "last"}));
    let asked = [
        ("Query".to_owned(), first),
        ("Query".to_owned(), second),
        ("Scan".to_owned(), json!({"ConsistentRead": true})),
    ];
    assert_eq!(sent(&kv), asked);
}

#[tokio::test]
async fn an_item_of_another_is_refused() {
    let whole =
        json!({"pk": {"S": "a/"}, "sk": {"S": "/"}, "value": {"B": "AA=="}, "stamp": {"S": "s"}});
    for (name, other) in [
        ("value", json!({"S": "text"})),
        ("value", json!({"B": "not base64"})),
        ("stamp", json!(null)),
        ("pk", json!({"N": "1"})),
        ("sk", json!({"S": "b"})),
    ] {
        let mut item = whole.clone();
        merge(&mut item, json!({name: other}));
        let kv = store(&[(200, json!({"Items": [item]}))]);
        assert_eq!(kv.list(&[]).await, Err(foreign()), "{name}");
    }
}

#[tokio::test]
async fn an_error_is_told_by_its_side() {
    let a = key(&["a"]);
    let missing = json!({"__type": "x#ResourceNotFoundException"});
    let refused = store(&[(400, missing)]).get(&a).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    let unanswered = [
        (UnansweredKind::Refused, FailedKind::Refused),
        (UnansweredKind::Unconnected, FailedKind::Unavailable),
        (UnansweredKind::TimedOut, FailedKind::Unavailable),
    ];
    for (unanswered, failed) in unanswered {
        let http = ScriptedHttp::default().failing(Method::Post, URL, unanswered);
        let (clock, random) = (FakeClock::default(), FakeRandom::of([]));
        let kv = DynamoDb::new(table(None), credentials(), http, clock, random).unwrap();
        assert_eq!(kv.get(&a).await.unwrap_err().failed(), failed);
        // There is nothing left to draw a versionstamp from.
        let undrawn = kv.set_if(&a, vec![], None).await.unwrap_err();
        assert_eq!(undrawn.failed(), FailedKind::Unavailable);
        assert_eq!(kv.http.sent().len(), 1);
    }
}

fn opened(table: Table) -> Result<String, StoreError> {
    let http = ScriptedHttp::default();
    let (clock, random) = (FakeClock::default(), FakeRandom::of([]));
    let kv = DynamoDb::new(table, credentials(), http, clock, random)?;
    Ok(kv.url)
}

#[test]
fn a_table_is_reached_in_its_region_s_partition_or_at_its_endpoint() {
    let in_region = |region: &str| Table {
        region: region.to_owned(),
        ..table(None)
    };
    for (table, url) in [
        (table(None), URL),
        (
            in_region("cn-north-1"),
            "https://dynamodb.cn-north-1.amazonaws.com.cn/",
        ),
        (
            in_region("us-iso-east-1"),
            "https://dynamodb.us-iso-east-1.c2s.ic.gov/",
        ),
        (
            in_region("us-gov-west-1"),
            "https://dynamodb.us-gov-west-1.amazonaws.com/",
        ),
        (
            table(Some("http://localhost:8000")),
            "http://localhost:8000/",
        ),
        (
            table(Some("https://db.example:443/x/")),
            "https://db.example:443/x/",
        ),
    ] {
        assert_eq!(opened(table), Ok(url.to_owned()));
    }
    let unreachable = "the URL is not the address of a host over HTTP or HTTPS, or a base URL has a query or a fragment";
    for endpoint in [
        "localhost",
        "data:,x",
        "",
        "https://bot:pass@db.example",
        "http://localhost:8000/?x=1",
    ] {
        let refused = opened(table(Some(endpoint)));
        assert_eq!(refused, Err(StoreError::refused(unreachable)), "{endpoint}");
    }
    let unnamed = "a region or a service is not named with ASCII letters, digits and `-` alone";
    for endpoint in [None, Some("http://localhost:8000")] {
        let elsewhere = Table {
            region: "x@evil.example/".to_owned(),
            ..table(endpoint)
        };
        assert_eq!(opened(elsewhere), Err(StoreError::refused(unnamed)));
    }
}

#[tokio::test]
async fn a_request_is_signed_for_dynamodb_in_the_table_s_region() {
    let kv = store(&[(200, json!({}))]);
    kv.get(&key(&["a"])).await.unwrap();
    let sent = kv.http.sent();
    let authorization = sent[0]
        .headers
        .get("authorization")
        .unwrap()
        .expose()
        .to_string();
    assert!(
        authorization.starts_with("AWS4-HMAC-SHA256 Credential=the id/"),
        "{authorization}"
    );
    assert!(
        authorization.contains("/eu-west-1/dynamodb/aws4_request, SignedHeaders=content-type;host;x-amz-date;x-amz-security-token;x-amz-target, Signature="),
        "{authorization}"
    );
    let token = sent[0].headers.get("x-amz-security-token").unwrap();
    assert_eq!(token.expose().as_str(), "the token");
}

#[test]
fn a_table_is_found_where_the_variables_say() {
    let vars = |pairs: &'static [(&'static str, &'static str)]| {
        move |name: &str| {
            let found = pairs.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| (*value).to_owned())
        }
    };
    let regional = Table::configured("notes", vars(&[("AWS_REGION", "eu-west-1")]));
    assert_eq!(regional, Ok(table(None)));
    let local = vars(&[
        ("AWS_REGION", "eu-west-1"),
        ("AWS_ENDPOINT_URL", "http://localhost:4566"),
        ("AWS_ENDPOINT_URL_DYNAMODB", "http://localhost:8000"),
    ]);
    let local = Table::configured("notes".to_owned(), local);
    assert_eq!(local, Ok(table(Some("http://localhost:8000"))));
    let unset = StoreError::refused("AWS_REGION is not set");
    assert_eq!(Table::configured("notes", vars(&[])), Err(unset.clone()));
    let empty = Table::configured("notes", vars(&[("AWS_REGION", "")]));
    assert_eq!(empty, Err(unset));
}

#[test]
fn nothing_prints_the_credentials() {
    let shown = format!("{:?} {:?}", store(&[]), credentials());
    assert!(
        shown.starts_with("DynamoDb { table: \"notes\", region: \"eu-west-1\", .. }"),
        "{shown}"
    );
    for secret in ["the id", "the secret", "the token"] {
        assert!(!shown.contains(secret), "{shown}");
    }
}

/// The store of `store`, laid out with other names, and a versionstamp of an
/// epoch and a count.
fn counting(answers: &[(u16, Value)]) -> DynamoDb<ScriptedHttp, FakeClock, FakeRandom> {
    let layout = Layout {
        partition: "part".to_owned(),
        sort: "name".to_owned(),
        value: "data".to_owned(),
        condition: Condition::Counted {
            epoch: "epoch".to_owned(),
            count: "count".to_owned(),
        },
    };
    store(answers).laid_out(layout).unwrap()
}

#[tokio::test]
async fn a_counted_value_is_made_at_one_and_counted_up_at_its_epoch() {
    let unexpected = serde_json::from_str::<Value>(UNEXPECTED).unwrap();
    let kv = counting(&[(200, json!({})), (200, json!({})), (400, unexpected)]);
    let a = key(&["a"]);
    let made = format!("{DRAWN}.1");
    assert_eq!(kv.set_if(&a, vec![0], None).await, Ok(Some(stamp(&made))));
    let replaced = kv.set_if(&a, vec![], Some(stamp("e.p.41"))).await;
    assert_eq!(replaced, Ok(Some(stamp("e.p.42"))));
    assert_eq!(kv.set_if(&a, vec![], Some(stamp("e.1"))).await, Ok(None));
    // A versionstamp no item has is not asked about.
    for unheld in ["e", "e.", "e.x", "e.-1"] {
        assert_eq!(kv.set_if(&a, vec![], Some(stamp(unheld))).await, Ok(None));
        assert_eq!(kv.delete_if(&a, stamp(unheld)).await, Ok(false));
    }
    let item = |value: &str, epoch: &str, count: &str| {
        json!({
            "part": {"S": "a/"}, "name": {"S": "/"}, "data": {"B": value},
            "epoch": {"S": epoch}, "count": {"N": count},
        })
    };
    let holding = |epoch: &str, count: &str| {
        json!({
            "ConditionExpression": "#epoch = :epoch AND #count = :count",
            "ExpressionAttributeNames": {"#epoch": "epoch", "#count": "count"},
            "ExpressionAttributeValues": {":epoch": {"S": epoch}, ":count": {"N": count}},
        })
    };
    let mut replacing = holding("e.p", "41");
    merge(&mut replacing, json!({"Item": item("", "e.p", "42")}));
    let mut stale = holding("e", "1");
    merge(&mut stale, json!({"Item": item("", "e", "2")}));
    let asked = [
        json!({
            "Item": item("AA==", DRAWN, "1"),
            "ConditionExpression": "attribute_not_exists(#pk)",
            "ExpressionAttributeNames": {"#pk": "part"},
        }),
        replacing,
        stale,
    ];
    assert_eq!(sent(&kv), asked.map(|asked| ("PutItem".to_owned(), asked)));
}

#[tokio::test]
async fn a_counted_value_is_read_and_deleted_at_its_epoch_and_count() {
    let item = json!({
        "part": {"S": "a/"}, "name": {"S": "/b/"}, "data": {"B": "AP8="},
        "epoch": {"S": "e"}, "count": {"N": "3"},
    });
    let kv = counting(&[
        (200, json!({"Item": item})),
        (200, json!({})),
        (200, json!({"Items": [item]})),
    ]);
    let found = kv.get(&key(&["a", "b"])).await.unwrap().unwrap();
    assert_eq!(found.versionstamp, stamp("e.3"));
    assert_eq!(found.value, [0, 0xff]);
    assert_eq!(
        kv.delete_if(&key(&["a", "b"]), stamp("e.3")).await,
        Ok(true)
    );
    let listed = kv.list(&key(&["a"])).await.unwrap();
    assert_eq!(listed.len(), 1);
    let asked = sent(&kv);
    assert_eq!(
        asked[1].1,
        json!({
            "Key": {"part": {"S": "a/"}, "name": {"S": "/b/"}},
            "ConditionExpression": "#epoch = :epoch AND #count = :count",
            "ExpressionAttributeNames": {"#epoch": "epoch", "#count": "count"},
            "ExpressionAttributeValues": {":epoch": {"S": "e"}, ":count": {"N": "3"}},
        })
    );
    assert_eq!(
        asked[2].1["ExpressionAttributeNames"],
        json!({"#pk": "part", "#sk": "name"})
    );
}

#[tokio::test]
async fn an_item_without_its_epoch_or_count_is_another_s() {
    let whole = json!({
        "part": {"S": "a/"}, "name": {"S": "/"}, "data": {"B": "AA=="},
        "epoch": {"S": "e"}, "count": {"N": "1"},
    });
    for (name, other) in [("epoch", json!({"N": "1"})), ("count", json!({"S": "1"}))] {
        let mut item = whole.clone();
        merge(&mut item, json!({name: other}));
        let kv = counting(&[(200, json!({"Items": [item]}))]);
        assert_eq!(kv.list(&[]).await, Err(foreign()), "{name}");
    }
}

#[tokio::test]
async fn a_count_at_its_end_is_written_no_further() {
    let kv = counting(&[]);
    let last = stamp(&format!("e.{}", u64::MAX));
    let refused = kv
        .set_if(&key(&["a"]), vec![], Some(last))
        .await
        .unwrap_err();
    assert_eq!(
        refused.reason(),
        "an item was written as often as it can be"
    );
    assert_eq!(sent(&kv), []);
}

#[test]
fn a_layout_that_names_an_attribute_twice_is_refused() {
    let twice = Layout {
        sort: "pk".to_owned(),
        ..Layout::default()
    };
    let refused = store(&[]).laid_out(twice).err().unwrap();
    assert_eq!(refused.reason(), "the layout: two attributes have one name");
}
