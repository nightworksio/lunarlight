use lunarlight_http::{Headers, Method, Response, UnansweredKind};
use lunarlight_secret::Secret;
use lunarlight_store::FailedKind;
use lunarlight_testkit::{FakeProvide, FakeRandom, ScriptedHttp, StoppedClock, key};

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

/// A client that answers `answers`, in order.
fn scripted(answers: &[(u16, Value)]) -> ScriptedHttp {
    answers
        .iter()
        .fold(ScriptedHttp::default(), |http, (status, body)| {
            let response = Response::new(*status, Headers::new(), body.to_string());
            http.answering(Method::Post, URL, response)
        })
}

/// The store whose requests are answered with `answers`, in order, which
/// draws the versionstamps of eight writes.
fn store(answers: &[(u16, Value)]) -> DynamoDbKv<ScriptedHttp, StoppedClock, FakeRandom> {
    let http = scripted(answers);
    let random = FakeRandom::of(vec![0xab; 128]);
    DynamoDbKv::one_region_or_mrsc(
        table(None),
        credentials(),
        http,
        StoppedClock::default(),
        random,
    )
    .unwrap()
}

/// What `store` was sent: each action, and what was asked of it. Each but a
/// transaction names the table, and a transaction names it in each item.
fn sent<C, R>(store: &DynamoDbKv<ScriptedHttp, C, R>) -> Vec<(String, Value)> {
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
        let named = (action != "TransactWriteItems").then(|| json!("notes"));
        assert_eq!(table, named);
        (action, body)
    });
    sent.collect()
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

/// A set that makes its key, one that replaces it, and a delete.
fn batch() -> Vec<Write> {
    vec![
        Write::Set {
            key: key(&["a"]),
            value: vec![0, 0xff],
            expected: None,
        },
        Write::Set {
            key: key(&["b"]),
            value: vec![],
            expected: Some(stamp("s")),
        },
        Write::Delete {
            key: key(&["c"]),
            expected: stamp("t"),
        },
    ]
}

#[tokio::test]
async fn a_batch_is_one_transaction_of_a_put_or_a_delete_for_each_write() {
    let kv = store(&[(200, json!({}))]).in_one_region();
    assert_eq!(kv.together(), 100);
    let written = kv.write_together(batch()).await;
    let made = Some(stamp(DRAWN));
    assert_eq!(
        written,
        Ok(Together::Written(vec![made.clone(), made, None]))
    );
    let at = |name: &str| json!({"pk": {"S": format!("{name}/")}, "sk": {"S": "/"}});
    let item = |name: &str, value: &str| {
        let mut item = at(name);
        merge(
            &mut item,
            json!({"value": {"B": value}, "stamp": {"S": DRAWN}}),
        );
        item
    };
    let holding = |stamp: &str| {
        json!({
            "TableName": "notes",
            "ConditionExpression": "#stamp = :stamp",
            "ExpressionAttributeNames": {"#stamp": "stamp"},
            "ExpressionAttributeValues": {":stamp": {"S": stamp}},
        })
    };
    let mut made = json!({
        "TableName": "notes",
        "ConditionExpression": "attribute_not_exists(#pk)",
        "ExpressionAttributeNames": {"#pk": "pk"},
    });
    merge(&mut made, json!({"Item": item("a", "AP8=")}));
    let mut replaced = holding("s");
    merge(&mut replaced, json!({"Item": item("b", "")}));
    let mut deleted = holding("t");
    merge(&mut deleted, json!({"Key": at("c")}));
    let asked = json!({"TransactItems": [
        {"Put": made},
        {"Put": replaced},
        {"Delete": deleted},
    ]});
    assert_eq!(sent(&kv), [("TransactWriteItems".to_owned(), asked)]);
}

#[tokio::test]
async fn a_key_that_is_checked_is_a_condition_of_the_transaction_and_writes_nothing() {
    let kv = store(&[(200, json!({}))]).in_one_region();
    let checks = vec![
        Write::Check {
            key: key(&["a"]),
            expected: Some(stamp("s")),
        },
        Write::Check {
            key: key(&["b"]),
            expected: None,
        },
    ];
    let written = kv.write_together(checks).await;
    assert_eq!(written, Ok(Together::Written(vec![None, None])));
    let asked = json!({"TransactItems": [
        {"ConditionCheck": {
            "TableName": "notes",
            "Key": {"pk": {"S": "a/"}, "sk": {"S": "/"}},
            "ConditionExpression": "#stamp = :stamp",
            "ExpressionAttributeNames": {"#stamp": "stamp"},
            "ExpressionAttributeValues": {":stamp": {"S": "s"}},
        }},
        {"ConditionCheck": {
            "TableName": "notes",
            "Key": {"pk": {"S": "b/"}, "sk": {"S": "/"}},
            "ConditionExpression": "attribute_not_exists(#pk)",
            "ExpressionAttributeNames": {"#pk": "pk"},
        }},
    ]});
    assert_eq!(sent(&kv), [("TransactWriteItems".to_owned(), asked)]);
}

#[tokio::test]
async fn a_cancelled_batch_names_the_write_whose_condition_did_not_hold() {
    let cancelled = |codes: &[&str]| {
        let reasons: Vec<Value> = codes.iter().map(|code| json!({"Code": code})).collect();
        let body = json!({
            "__type": "com.amazonaws.dynamodb.v20120810#TransactionCanceledException",
            "CancellationReasons": reasons,
        });
        (400, body)
    };
    let kv = store(&[
        cancelled(&["None", "ConditionalCheckFailed", "None"]),
        cancelled(&["None", "None", "None", "ConditionalCheckFailed"]),
        cancelled(&["None", "TransactionConflict", "None"]),
        (400, serde_json::from_str::<Value>(UNEXPECTED).unwrap()),
    ])
    .in_one_region();
    let moved = Together::Moved {
        place: 1,
        key: key(&["b"]),
    };
    assert_eq!(kv.write_together(batch()).await, Ok(moved));
    let unsent = kv.write_together(batch()).await.unwrap_err();
    assert_eq!(unsent.failed(), FailedKind::Unavailable);
    let conflict = kv.write_together(batch()).await.unwrap_err();
    assert_eq!(conflict.failed(), FailedKind::Unavailable);
    let single = kv.write_together(batch()).await.unwrap_err();
    assert_eq!(single.failed(), FailedKind::Refused);
    assert_eq!(sent(&kv).len(), 4);
}

#[tokio::test]
async fn a_store_that_may_be_over_several_regions_writes_nothing_together() {
    let kv = store(&[]);
    assert_eq!(kv.together(), 0);
    let refused = kv.write_together(batch()).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert_eq!(
        kv.write_together(Vec::new()).await,
        Ok(Together::Written(Vec::new()))
    );
    let most = (0..=100).map(|number| Write::Delete {
        key: key(&[number.to_string().as_str()]),
        expected: stamp("s"),
    });
    let kv = kv.in_one_region();
    let refused = kv.write_together(most.collect()).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert_eq!(sent(&kv), []);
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
async fn the_keys_are_read_without_the_values() {
    let item = |rest: &str| json!({"pk": {"S": "a/"}, "sk": {"S": rest}});
    let kv = store(&[
        (
            200,
            json!({"Items": [item("/b/"), item("/b/c/")], "LastEvaluatedKey": "last"}),
        ),
        (200, json!({"Items": [item("/b/d/")]})),
        (200, json!({"Items": [item("/")]})),
        (
            200,
            json!({"Items": [{"pk": {"S": "a"}, "sk": {"S": "/"}}]}),
        ),
    ]);
    let under = vec![key(&["a", "b", "c"]), key(&["a", "b", "d"])];
    assert_eq!(kv.keys(&key(&["a", "b"])).await, Ok(under));
    assert_eq!(kv.keys(&[]).await, Ok(vec![key(&["a"])]));
    assert_eq!(kv.keys(&[]).await, Err(foreign()));
    let first = json!({
        "KeyConditionExpression": "#pk = :pk AND begins_with(#sk, :sk)",
        "ProjectionExpression": "#pk, #sk",
        "ExpressionAttributeNames": {"#pk": "pk", "#sk": "sk"},
        "ExpressionAttributeValues": {":pk": {"S": "a/"}, ":sk": {"S": "/b/"}},
        "ConsistentRead": true,
    });
    let mut second = first.clone();
    merge(&mut second, json!({"ExclusiveStartKey": "last"}));
    let scan = json!({
        "ProjectionExpression": "#pk, #sk",
        "ExpressionAttributeNames": {"#pk": "pk", "#sk": "sk"},
        "ConsistentRead": true,
    });
    let asked = [
        ("Query".to_owned(), first),
        ("Query".to_owned(), second),
        ("Scan".to_owned(), scan.clone()),
        ("Scan".to_owned(), scan),
    ];
    assert_eq!(sent(&kv), asked);
}

#[tokio::test]
async fn a_page_is_one_request_that_goes_on_after_a_key() {
    let at = |first: &str, rest: &str| json!({"pk": {"S": first}, "sk": {"S": rest}});
    let kv = store(&[
        (
            200,
            json!({"Items": [at("a/", "/b/c/")], "LastEvaluatedKey": at("a/", "/b/c/")}),
        ),
        (200, json!({"Items": []})),
        (
            200,
            json!({"Items": [at("a/", "/")], "LastEvaluatedKey": at("a/", "/")}),
        ),
        (200, json!({"Items": [at("b/", "/")]})),
    ]);
    let (one, prefix) = (PageSize::new(1).unwrap(), key(&["a", "b"]));
    let first = kv.page(&prefix, None, one).await.unwrap();
    assert_eq!(first.keys, [key(&["a", "b", "c"])]);
    let last = kv.page(&prefix, first.next, one).await.unwrap();
    assert_eq!((last.keys, last.next), (Vec::new(), None));
    let first = kv.page(&[], None, one).await.unwrap();
    assert_eq!(first.keys, [key(&["a"])]);
    let last = kv.page(&[], first.next, one).await.unwrap();
    assert_eq!((last.keys, last.next), (vec![key(&["b"])], None));
    let query = |from: Value| {
        json!({
            "KeyConditionExpression": "#pk = :pk AND begins_with(#sk, :sk)",
            "ProjectionExpression": "#pk, #sk",
            "ExpressionAttributeNames": {"#pk": "pk", "#sk": "sk"},
            "ExpressionAttributeValues": {":pk": {"S": "a/"}, ":sk": {"S": "/b/"}},
            "ConsistentRead": true,
            "Limit": 1,
            "ExclusiveStartKey": from,
        })
    };
    let scan = json!({
        "ProjectionExpression": "#pk, #sk",
        "ExpressionAttributeNames": {"#pk": "pk", "#sk": "sk"},
        "ConsistentRead": true,
        "Limit": 1,
    });
    let mut on = scan.clone();
    merge(&mut on, json!({"ExclusiveStartKey": at("a/", "/")}));
    let asked = [
        // The first page starts past the item of the prefix itself.
        ("Query".to_owned(), query(at("a/", "/b/"))),
        ("Query".to_owned(), query(at("a/", "/b/c/"))),
        ("Scan".to_owned(), scan),
        ("Scan".to_owned(), on),
    ];
    assert_eq!(sent(&kv), asked);
}

#[tokio::test]
async fn a_page_goes_on_from_no_place_but_one_under_its_prefix() {
    let at = |first: &str, rest: &str| json!({"pk": {"S": first}, "sk": {"S": rest}});
    let (one, a) = (PageSize::new(1).unwrap(), key(&["a"]));
    // A cursor of another prefix is asked of no table.
    let kv = store(&[]);
    let elsewhere = Cursor::after(&key(&["b"]), &key(&["b", "c"])).unwrap();
    let refused = kv.page(&a, Some(elsewhere), one).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert_eq!(kv.http.sent().len(), 0);
    assert_eq!(kv.http.finish(), Ok(()));
    // Nor does a table that stops at an item of another give a cursor.
    for stopped in [json!("last"), at("a", "/"), at("b/", "/c/")] {
        let kv = store(&[(200, json!({"Items": [], "LastEvaluatedKey": stopped}))]);
        let refused = kv.page(&a, None, one).await.unwrap_err();
        assert_eq!(refused.failed(), FailedKind::Refused, "{stopped}");
        assert_eq!(kv.http.finish(), Ok(()));
    }
    let kv = store(&[(200, json!({"Items": [at("a", "/")]}))]);
    assert_eq!(kv.page(&a, None, one).await, Err(foreign()));
    assert_eq!(kv.http.finish(), Ok(()));
}

#[tokio::test]
async fn a_page_that_names_no_items_holds_none() {
    let kv = store(&[(200, json!({"Count": 0, "ScannedCount": 0}))]);
    assert_eq!(kv.list(&[]).await, Ok(Vec::new()));
    assert_eq!(kv.http.finish(), Ok(()));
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
        assert_eq!(kv.http.finish(), Ok(()), "{name}");
    }
}

#[tokio::test]
async fn an_error_is_told_by_its_side() {
    let a = key(&["a"]);
    let missing = json!({"__type": "x#ResourceNotFoundException"});
    let kv = store(&[(400, missing)]);
    let refused = kv.get(&a).await.unwrap_err();
    assert_eq!(refused.failed(), FailedKind::Refused);
    assert_eq!(kv.http.finish(), Ok(()));
    let unanswered = [
        (UnansweredKind::Unsendable, FailedKind::Refused),
        (UnansweredKind::Refused, FailedKind::Refused),
        (UnansweredKind::Unconnected, FailedKind::Unavailable),
        (UnansweredKind::TimedOut, FailedKind::Unavailable),
    ];
    for (unanswered, failed) in unanswered {
        let http = ScriptedHttp::default().failing(Method::Post, URL, unanswered);
        let (clock, random) = (StoppedClock::default(), FakeRandom::of([]));
        let kv = DynamoDbKv::one_region_or_mrsc(table(None), credentials(), http, clock, random)
            .unwrap();
        assert_eq!(kv.get(&a).await.unwrap_err().failed(), failed);
        // There is nothing left to draw a versionstamp from.
        let undrawn = kv.set_if(&a, vec![], None).await.unwrap_err();
        assert_eq!(undrawn.failed(), FailedKind::Unavailable);
        assert_eq!(kv.http.sent().len(), 1);
        assert_eq!(kv.http.finish(), Ok(()));
    }
}

fn opened(table: Table) -> Result<String, StoreError> {
    let http = ScriptedHttp::default();
    let (clock, random) = (StoppedClock::default(), FakeRandom::of([]));
    let kv = DynamoDbKv::one_region_or_mrsc(table, credentials(), http, clock, random)?;
    assert_eq!(kv.http.finish(), Ok(()), "opening sends nothing");
    Ok(kv.endpoint.at("/"))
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
    // The sentence is `aws`'s, which says how AWS names a region.
    let unnamed = lunarlight_aws::Error::Name;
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
    assert_eq!(kv.http.finish(), Ok(()));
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
    let default = vars(&[("AWS_REGION", ""), ("AWS_DEFAULT_REGION", "eu-west-1")]);
    assert_eq!(Table::configured("notes", default), Ok(table(None)));
    let unset = StoreError::refused("neither AWS_REGION nor AWS_DEFAULT_REGION is set");
    assert_eq!(Table::configured("notes", vars(&[])), Err(unset.clone()));
    let empty = Table::configured("notes", vars(&[("AWS_REGION", "")]));
    assert_eq!(empty, Err(unset));
}

/// What a provider answers, whose credentials have the session token `token`.
fn lasting(token: &'static str) -> lunarlight_aws::Dated {
    let keys = credentials().with_session_token(Secret::new(token));
    lunarlight_aws::Dated::lasting(keys)
}

#[tokio::test]
async fn each_request_is_signed_with_what_the_provider_answers_then() {
    let http = scripted(&[(200, json!({})), (200, json!({}))]);
    let provider = FakeProvide::answering(Ok(lasting("first"))).then(Ok(lasting("second")));
    let (clock, random) = (StoppedClock::default(), FakeRandom::of([]));
    let kv = DynamoDbKv::one_region_or_mrsc(table(None), &provider, http, clock, random).unwrap();
    kv.get(&key(&["a"])).await.unwrap();
    kv.get(&key(&["a"])).await.unwrap();
    assert_eq!(kv.http.finish(), Ok(()));
    let tokens: Vec<String> = kv
        .http
        .sent()
        .iter()
        .map(|sent| {
            let token = sent.headers.get("x-amz-security-token").unwrap();
            token.expose().as_str().to_owned()
        })
        .collect();
    assert_eq!(tokens, ["first", "second"]);
}

#[tokio::test]
async fn credentials_that_cannot_be_had_send_nothing_and_are_told_by_their_kind() {
    for (kind, failed) in [
        (CredentialsKind::Unavailable, FailedKind::Unavailable),
        (CredentialsKind::Refused, FailedKind::Refused),
        (CredentialsKind::Malformed, FailedKind::Refused),
    ] {
        let provider =
            FakeProvide::answering(Err(CredentialsError::new(kind, "the source failed")));
        let (clock, random) = (StoppedClock::default(), FakeRandom::of([]));
        let http = ScriptedHttp::default();
        let kv =
            DynamoDbKv::one_region_or_mrsc(table(None), provider, http, clock, random).unwrap();
        let error = kv.get(&key(&["a"])).await.unwrap_err();
        assert_eq!(error.failed(), failed, "{kind:?}");
        assert_eq!(kv.http.finish(), Ok(()));
        assert_eq!(kv.http.sent().len(), 0);
    }
    // Credentials no header carries are refused as the request is signed.
    let broken = Credentials::new(Secret::new("the\nid"), Secret::new("key"));
    let (clock, random) = (StoppedClock::default(), FakeRandom::of([]));
    let http = ScriptedHttp::default();
    let kv = DynamoDbKv::one_region_or_mrsc(table(None), broken, http, clock, random).unwrap();
    let error = kv.get(&key(&["a"])).await.unwrap_err();
    assert_eq!(error.failed(), FailedKind::Refused);
    assert_eq!(kv.http.sent().len(), 0);
}

/// The URL of the store in `table`, in a private network.
fn opened_privately(table: Table) -> Result<String, StoreError> {
    let http = ScriptedHttp::default();
    let (clock, random) = (StoppedClock::default(), FakeRandom::of([]));
    let kv = DynamoDbKv::in_private_network(table, credentials(), http, clock, random)?;
    assert_eq!(kv.http.finish(), Ok(()), "opening sends nothing");
    Ok(kv.endpoint.at("/"))
}

#[test]
fn a_table_in_a_private_network_is_reached_over_plain_http_when_the_caller_says_so() {
    let compose = table(Some("http://dynamodb-local:8000"));
    let unreachable = "the URL is not the address of a host over HTTP or HTTPS, or a base URL has a query or a fragment";
    assert_eq!(
        opened(compose.clone()),
        Err(StoreError::refused(unreachable))
    );
    let private = opened_privately(compose.clone());
    assert_eq!(private, Ok("http://dynamodb-local:8000/".to_owned()));
    assert_eq!(opened_privately(table(None)), Ok(URL.to_owned()));
    let refused = opened_privately(table(Some("ftp://dynamodb-local")));
    assert_eq!(refused, Err(StoreError::refused(unreachable)));
    let elsewhere = Table {
        region: "x@evil.example/".to_owned(),
        ..compose
    };
    let unnamed = lunarlight_aws::Error::Name;
    assert_eq!(
        opened_privately(elsewhere),
        Err(StoreError::refused(unnamed))
    );
}

#[test]
fn nothing_prints_the_credentials() {
    let kv = store(&[]);
    let shown = format!("{kv:?} {:?}", credentials());
    assert!(
        shown.starts_with("DynamoDbKv { table: \"notes\", region: \"eu-west-1\", .. }"),
        "{shown}"
    );
    for secret in ["the id", "the secret", "the token"] {
        assert!(!shown.contains(secret), "{shown}");
    }
    assert_eq!(kv.http.finish(), Ok(()));
}

/// The store made with the nonce `nonce`, whose requests are answered with
/// `answers`, in order.
fn nonced(
    nonce: &str,
    answers: &[(u16, Value)],
) -> Result<DynamoDbKv<ScriptedHttp, StoppedClock, Undrawn>, StoreError> {
    let (http, clock) = (scripted(answers), StoppedClock::default());
    DynamoDbKv::one_region_or_mrsc(table(None), credentials(), http, clock, Undrawn)?
        .with_nonce(nonce)
}

#[tokio::test]
async fn a_store_given_a_nonce_counts_its_versionstamps_from_it() {
    let kv = nonced("run-7f", &[(200, json!({})), (200, json!({}))]).unwrap();
    let a = key(&["a"]);
    assert_eq!(
        kv.set_if(&a, vec![1], None).await,
        Ok(Some(stamp("run-7f-0")))
    );
    let replaced = kv.set_if(&a, vec![2], Some(stamp("run-7f-0"))).await;
    assert_eq!(replaced, Ok(Some(stamp("run-7f-1"))));
    let written: Vec<Value> = sent(&kv)
        .into_iter()
        .map(|(_, asked)| asked["Item"]["stamp"].clone())
        .collect();
    assert_eq!(
        written,
        [json!({"S": "run-7f-0"}), json!({"S": "run-7f-1"})]
    );
}

#[tokio::test]
async fn stores_given_one_nonce_count_on_from_one_count() {
    let answers = [(200, json!({})), (200, json!({}))];
    let (first, second) = (nonced("shared", &answers), nonced("shared", &answers[..1]));
    let (first, second) = (first.unwrap(), second.unwrap());
    let a = key(&["a"]);
    let made = first.set_if(&a, vec![1], None).await;
    assert_eq!(made, Ok(Some(stamp("shared-0"))));
    let made = second.set_if(&a, vec![2], Some(stamp("shared-0"))).await;
    assert_eq!(made, Ok(Some(stamp("shared-1"))));
    let made = first.set_if(&a, vec![3], Some(stamp("shared-1"))).await;
    assert_eq!(made, Ok(Some(stamp("shared-2"))));
    assert_eq!(
        (first.http.finish(), second.http.finish()),
        (Ok(()), Ok(()))
    );
    drop((first, second));
    // A store given the nonce after the others are gone goes on from them.
    let later = nonced("shared", &answers[..1]).unwrap();
    let made = later.set_if(&a, vec![4], Some(stamp("shared-2"))).await;
    assert_eq!(made, Ok(Some(stamp("shared-3"))));
    assert_eq!(later.http.finish(), Ok(()));
}

#[tokio::test]
async fn a_store_given_a_nonce_is_refused_an_empty_one_and_a_count_past_its_last() {
    let empty = nonced("", &[]).err();
    assert_eq!(empty, Some(StoreError::refused("the nonce is empty")));
    // The count is the process's, so this nonce is this test's alone.
    let kv = nonced("spent", &[]).unwrap();
    if let Stamps::Counted { made, .. } = &kv.stamps {
        made.store(u64::MAX, Ordering::Relaxed);
    }
    let spent = kv.set_if(&key(&["a"]), vec![], None).await.unwrap_err();
    assert_eq!(spent.failed(), FailedKind::Refused);
    assert_eq!(
        spent.reason(),
        "the store has made as many versionstamps as it can count"
    );
    assert_eq!(kv.http.sent().len(), 0);
    assert_eq!(kv.http.finish(), Ok(()));
}

#[tokio::test]
async fn a_nonce_is_held_to_what_fits_beside_the_longest_key() {
    let longest = nonced(&"n".repeat(MOST_NONCE), &[]).unwrap();
    assert_eq!(longest.http.finish(), Ok(()));
    let longer = nonced(&"n".repeat(MOST_NONCE + 1), &[]).err();
    let refused = StoreError::refused("the nonce is longer than 256 bytes");
    assert_eq!(longer, Some(refused));
}

#[tokio::test]
async fn a_key_or_a_value_past_what_is_written_is_refused_before_anything_is_sent() {
    let kv = store(&[]);
    // An item's 400 KB, less 2 KB for its key, its versionstamp and the
    // names of its attributes.
    assert_eq!(kv.most_value(), 407_552);
    let larger = kv.set_if(&key(&["a"]), vec![0; 407_553], None).await;
    let refused = StoreError::refused("the value is larger than the 407552 bytes the store keeps");
    assert_eq!(larger, Err(refused));
    let longer = vec!["k".repeat(MOST_KEY_BYTES)];
    let refused = kv.set_if(&longer, vec![], None).await.err();
    assert_eq!(refused, key_held(&longer, MOST_KEY_BYTES).err());
    assert_eq!(kv.http.finish(), Ok(()));
}

/// DynamoDB refuses to be asked of a partition key of more than 2048 bytes and
/// of a sort key of more than 1024, each with the `/` that closes a part.
#[tokio::test]
async fn nothing_is_at_a_key_no_item_can_have_and_dynamodb_is_not_asked_of_it() {
    let kv = store(&[]).in_one_region();
    let stamp = || stamp("s");
    for longer in [
        vec!["k".repeat(2048)],
        vec!["a".to_owned(), "k".repeat(1023)],
    ] {
        assert_eq!(kv.get(&longer).await, Ok(None));
        assert_eq!(kv.delete_if(&longer, stamp()).await, Ok(false));
        assert_eq!(kv.list(&longer).await, Ok(Vec::new()));
        assert_eq!(kv.keys(&longer).await, Ok(Vec::new()));
        let page = kv.page(&longer, None, PageSize::new(1).unwrap()).await;
        let none = Page {
            keys: Vec::new(),
            next: None,
        };
        assert_eq!(page, Ok(none));
        let check = Write::Check {
            key: longer.clone(),
            expected: None,
        };
        let held = kv.write_together(vec![check.clone()]).await;
        assert_eq!(held, Ok(Together::Written(vec![None])));
        let gone = Write::Delete {
            key: longer.clone(),
            expected: stamp(),
        };
        let other = Write::Check {
            key: key(&["a"]),
            expected: None,
        };
        let moved = kv.write_together(vec![other, gone]).await;
        let at = Together::Moved {
            place: 1,
            key: longer,
        };
        assert_eq!(moved, Ok(at));
    }
    assert_eq!(kv.http.finish(), Ok(()));
}

/// The longest keys DynamoDB takes are asked of, and a check that is not sent
/// moves no other write's place.
#[tokio::test]
async fn a_key_an_item_can_have_is_asked_of_however_long_it_is() {
    let reasons = json!([{"Code": "None"}, {"Code": "ConditionalCheckFailed"}]);
    let kind = "com.amazonaws.dynamodb.v20120810#TransactionCanceledException";
    let cancelled = json!({"__type": kind, "CancellationReasons": reasons});
    let kv = store(&[(200, json!({})), (200, json!({})), (400, cancelled)]).in_one_region();
    for longest in [
        vec!["k".repeat(2047)],
        vec!["a".to_owned(), "k".repeat(1022)],
    ] {
        assert_eq!(kv.get(&longest).await, Ok(None));
    }
    let unnamed = Write::Check {
        key: vec!["k".repeat(2048)],
        expected: None,
    };
    let set = |name: &str| Write::Set {
        key: key(&[name]),
        value: Vec::new(),
        expected: None,
    };
    let moved = kv.write_together(vec![unnamed, set("a"), set("b")]).await;
    let at = Together::Moved {
        place: 2,
        key: key(&["b"]),
    };
    assert_eq!(moved, Ok(at));
    assert_eq!(sent(&kv).len(), 3);
}

#[test]
fn a_table_shows_its_endpoint_without_the_login_in_it() {
    let shown = format!("{:?}", table(Some("http://user:pass@localhost:8000/")));
    assert!(
        !shown.contains("pass") && !shown.contains("user"),
        "{shown}"
    );
    assert!(shown.contains("\"http://localhost:8000\""), "{shown}");
    assert!(
        shown.contains("notes") && shown.contains("eu-west-1"),
        "{shown}"
    );
}
