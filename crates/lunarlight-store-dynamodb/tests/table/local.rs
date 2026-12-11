use std::sync::Arc;

use lunarlight_clock::SystemClock;
use lunarlight_http::{Headers, Http, HttpError, Request, Response, UnansweredKind};
use lunarlight_rand::SystemRandom;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_store::Kv as _;
use lunarlight_store_dynamodb::{Credentials, DynamoDb, Table};
use lunarlight_testkit::conformance::{kv_conformance, lease_conformance};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

/// As much of an HTTP client as a server on loopback needs. It keeps what it was
/// answered last.
struct Plain(Arc<str>);

impl Plain {
    async fn sent(&self, request: &Request) -> std::io::Result<Response> {
        let mut stream = TcpStream::connect(&*self.0).await?;
        let length = request.body.len();
        let mut head = format!(
            "POST / HTTP/1.1\r\nHost: {}\r\nContent-Length: {length}\r\nConnection: close\r\n",
            self.0
        );
        for (name, value) in &request.headers {
            head.extend([name, ": ", &value.expose(), "\r\n"]);
        }
        stream.write_all(head.as_bytes()).await?;
        stream.write_all(b"\r\n").await?;
        stream.write_all(&request.body).await?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await?;
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        assert!(head.to_lowercase().contains("content-length:"), "{head}");
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        Ok(Response::new(status, Headers::new(), body))
    }
}

impl Http for Plain {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let broken = |error| HttpError::new(UnansweredKind::Broken, &request.url, error);
        self.sent(&request).await.map_err(broken)
    }
}

/// Makes the table `name`, as the documentation of `DynamoDb` says to, with its
/// partition key and its sort key named `keys`.
async fn made(host: &str, name: &str, (partition, sort): (&str, &str)) {
    let attribute = |name: &str| serde_json::json!({"AttributeName": name, "AttributeType": "S"});
    let keyed =
        |name: &str, kind: &str| serde_json::json!({"AttributeName": name, "KeyType": kind});
    let table = serde_json::json!({
        "TableName": name,
        "BillingMode": "PAY_PER_REQUEST",
        "AttributeDefinitions": [attribute(partition), attribute(sort)],
        "KeySchema": [keyed(partition, "HASH"), keyed(sort, "RANGE")],
    });
    let url = SecretText::plain(format!("http://{host}/"));
    let signature = "AWS4-HMAC-SHA256 Credential=lunarlight/20260101/eu-west-1/dynamodb/aws4_request, SignedHeaders=host, Signature=0";
    let request = Request::new(lunarlight_http::Method::Post, url)
        .header(
            "X-Amz-Target",
            SecretText::plain("DynamoDB_20120810.CreateTable"),
        )
        .header(
            "Content-Type",
            SecretText::plain("application/x-amz-json-1.0"),
        )
        .header("Authorization", SecretText::plain(signature))
        .body(table.to_string());
    let made = Plain(host.into()).send(request).await.unwrap();
    let said = String::from_utf8(made.body.unwrap()).unwrap();
    assert!(
        made.status == 200 || said.contains("ResourceInUse"),
        "{said}"
    );
}

fn credentials() -> Credentials {
    Credentials {
        access_key_id: Secret::new("lunarlight"),
        secret_access_key: Secret::new("lunarlight"),
        session_token: None,
    }
}

#[tokio::test]
#[ignore = "it needs DynamoDB Local, which LUNARLIGHT_TEST_DYNAMODB is the host and port of"]
async fn a_table_passes_the_suite() {
    let host = std::env::var("LUNARLIGHT_TEST_DYNAMODB").unwrap();
    made(&host, "notes", ("pk", "sk")).await;
    let table = Table {
        name: "notes".to_owned(),
        region: "eu-west-1".to_owned(),
        endpoint: Some(format!("http://{host}")),
    };
    let http = Plain(host.as_str().into());
    let kv = DynamoDb::new(table, credentials(), http, SystemClock, SystemRandom).unwrap();
    kv_conformance().run(&kv).await.unwrap();
    lease_conformance().run(&kv).await.unwrap();

    // More than one page of a query, which is 1 MB.
    let large = |n: u8| ["large".to_owned(), n.to_string()];
    for n in 0..5 {
        if kv.get(&large(n)).await.unwrap().is_none() {
            kv.set_if(&large(n), vec![n; 250_000], None).await.unwrap();
        }
    }
    let listed = kv.list(&["large".to_owned()]).await.unwrap();
    assert_eq!(listed.len(), 5);
}

#[tokio::test]
#[ignore = "it needs DynamoDB Local, which LUNARLIGHT_TEST_DYNAMODB is the host and port of"]
async fn a_table_in_another_layout_passes_the_suite() {
    let host = std::env::var("LUNARLIGHT_TEST_DYNAMODB").unwrap();
    made(&host, "counted", ("part", "name")).await;
    let table = Table {
        name: "counted".to_owned(),
        region: "eu-west-1".to_owned(),
        endpoint: Some(format!("http://{host}")),
    };
    let http = Plain(host.as_str().into());
    let kv = DynamoDb::new(table, credentials(), http, SystemClock, SystemRandom).unwrap();
    let kv = kv.laid_out(crate::modelled::counted()).unwrap();
    kv_conformance().run(&kv).await.unwrap();
    lease_conformance().run(&kv).await.unwrap();
}
