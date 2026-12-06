//! A table, as a key-value store.

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_clock::Clock;
use lunarlight_http::{Http, Method, Request, Unanswered};
use lunarlight_rand::Random;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_store::{Kv, Pair, Stamped, StoreError, Versionstamp};
use serde_json::{Map, Value, json};
use url::Url;

use crate::answer::answered;
use crate::key::{read, written};
use crate::signature::{Scope, signed};

/// Where a table is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// Its name.
    pub name: String,
    /// Its region, such as `eu-west-1`.
    pub region: String,
    /// The URL DynamoDB is reached at, where that is not the region's own: a local
    /// one, or one of a private network.
    pub endpoint: Option<String>,
}

/// What requests are signed with. Temporary credentials expire, and a store made
/// with the next ones goes on where this one stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    /// The id of the access key.
    pub access_key_id: Secret<String>,
    /// The secret of the access key.
    pub secret_access_key: Secret<String>,
    /// The session token, where the credentials are temporary.
    pub session_token: Option<Secret<String>>,
}

/// A key-value store in an Amazon DynamoDB table.
///
/// The table has a partition key `pk` and a sort key `sk`, both strings, and is this
/// store's alone:
///
/// ```sh
/// aws dynamodb create-table --table-name notes --billing-mode PAY_PER_REQUEST \
///   --attribute-definitions AttributeName=pk,AttributeType=S AttributeName=sk,AttributeType=S \
///   --key-schema AttributeName=pk,KeyType=HASH AttributeName=sk,KeyType=RANGE
/// ```
///
/// The first part of a key is its partition. DynamoDB serves each partition only so
/// fast, so spread what is written often over several first parts. An empty prefix
/// reads the whole table.
///
/// A key and its value are up to 400 KB together. A global table that takes writes
/// in several regions checks a write in its own region alone, so write to one.
pub struct DynamoDb<H, C, R> {
    table: String,
    region: String,
    url: String,
    host: String,
    credentials: Credentials,
    http: H,
    clock: C,
    random: R,
}

impl<H: Http, C: Clock, R: Random> DynamoDb<H, C, R> {
    /// The store in `table`, reached through `http`. `clock` tells the time a
    /// request is signed at, and `random` makes the versionstamps.
    ///
    /// # Errors
    ///
    /// When the region is none, or the endpoint is no URL of a host.
    pub fn new(
        table: Table,
        credentials: Credentials,
        http: H,
        clock: C,
        random: R,
    ) -> Result<Self, StoreError> {
        // The region is part of a host and of a header.
        let part = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        if !table.region.bytes().all(part) {
            return Err(StoreError::refused("the region is not the name of one"));
        }
        let own = || format!("https://dynamodb.{}.amazonaws.com", table.region);
        let url = Url::parse(&table.endpoint.unwrap_or_else(own)).ok();
        let reached = url.as_ref().and_then(|url| {
            let host = url.host_str()?;
            let host = url
                .port()
                .map_or(host.to_owned(), |port| format!("{host}:{port}"));
            Some((format!("{}://{host}/", url.scheme()), host))
        });
        let (url, host) =
            reached.ok_or_else(|| StoreError::refused("the endpoint is no URL of a host"))?;
        Ok(Self {
            table: table.name,
            region: table.region,
            url,
            host,
            credentials,
            http,
            clock,
            random,
        })
    }

    /// What DynamoDB answers to `action` on the table, with the members `asked` has.
    /// Nothing where a condition did not hold.
    async fn call(&self, action: &str, asked: Value) -> Result<Option<Value>, StoreError> {
        let mut body = Map::from_iter([("TableName".to_owned(), json!(self.table))]);
        body.extend(asked.as_object().cloned().unwrap_or_default());
        let target = format!("DynamoDB_20120810.{action}");
        // What is kept may be a credential, so it is in no log of requests.
        let request = Request::new(Method::Post, SecretText::plain(self.url.as_str()))
            .header(
                "Content-Type",
                SecretText::plain("application/x-amz-json-1.0"),
            )
            .header("X-Amz-Target", SecretText::plain(target))
            .sealed_body(Value::Object(body).to_string());
        let scope = Scope {
            host: &self.host,
            region: &self.region,
            service: "dynamodb",
        };
        let request = signed(request, scope, &self.credentials, self.clock.now());
        match self.http.send(request).await {
            Ok(response) => answered(&response),
            Err(error) if error.unanswered() == Unanswered::Refused => {
                Err(StoreError::refused(error))
            }
            Err(error) => Err(StoreError::unavailable(error)),
        }
    }
}

impl<H, C, R> fmt::Debug for DynamoDb<H, C, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DynamoDb")
            .field("table", &self.table)
            .field("region", &self.region)
            .finish_non_exhaustive()
    }
}

impl<H: Http, C: Clock, R: Random> Kv for DynamoDb<H, C, R> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let asked = json!({"Key": item(key)?, "ConsistentRead": true});
        let found = self.call("GetItem", asked).await?.unwrap_or_default();
        found.get("Item").map(stamped).transpose()
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        // Drawn for each write, so a key that is deleted and made again has another.
        let stamp = self.random.bytes(16).map_err(StoreError::unavailable)?;
        let stamp = base16ct::lower::encode_string(&stamp);
        let mut item = item(key)?;
        item.insert("value".to_owned(), json!({"B": STANDARD.encode(value)}));
        item.insert("stamp".to_owned(), json!({"S": stamp}));
        let absent = || json!({"ConditionExpression": "attribute_not_exists(pk)"});
        let mut asked = expected.as_ref().map_or_else(absent, holding);
        merge(&mut asked, json!({"Item": item}));
        let set = self.call("PutItem", asked).await?;
        Ok(set.map(|_| Versionstamp(stamp)))
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let mut asked = holding(&expected);
        merge(&mut asked, json!({"Key": item(key)?}));
        Ok(self.call("DeleteItem", asked).await?.is_some())
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let (action, mut asked) = if prefix.is_empty() {
            ("Scan", json!({}))
        } else {
            let (first, rest) = written(prefix)?;
            let under = json!({
                "KeyConditionExpression": "pk = :pk AND begins_with(sk, :sk)",
                "ExpressionAttributeValues": {":pk": {"S": first}, ":sk": {"S": rest}},
            });
            ("Query", under)
        };
        merge(&mut asked, json!({"ConsistentRead": true}));
        let mut pairs = Vec::new();
        loop {
            let page = self.call(action, asked.clone()).await?.unwrap_or_default();
            let items = page.get("Items").and_then(Value::as_array);
            for item in items.into_iter().flatten() {
                let key = text(item, "pk", "S").zip(text(item, "sk", "S"));
                let key = key
                    .and_then(|(first, rest)| read(first, rest))
                    .ok_or_else(foreign)?;
                let value = stamped(item)?.value;
                pairs.push(Pair { key, value });
            }
            match page.get("LastEvaluatedKey") {
                Some(last) => merge(&mut asked, json!({"ExclusiveStartKey": last})),
                None => break,
            }
        }
        // The key that the prefix is starts with itself.
        pairs.retain(|pair| pair.key != prefix);
        Ok(pairs)
    }
}

/// The key of the item that holds `key`.
fn item(key: &[String]) -> Result<Map<String, Value>, StoreError> {
    let (first, rest) = written(key)?;
    let attributes = [("pk", first), ("sk", rest)];
    let attributes = attributes.map(|(name, text)| (name.to_owned(), json!({"S": text})));
    Ok(attributes.into_iter().collect())
}

/// The condition that an item is at `expected`.
fn holding(expected: &Versionstamp) -> Value {
    json!({
        "ConditionExpression": "stamp = :stamp",
        "ExpressionAttributeValues": {":stamp": {"S": expected.0}},
    })
}

/// Sets the members of `more` in `asked`.
fn merge(asked: &mut Value, more: Value) {
    if let (Value::Object(asked), Value::Object(more)) = (asked, more) {
        asked.extend(more);
    }
}

/// The attribute `name` of `item`, of the type `kind`.
fn text<'a>(item: &'a Value, name: &str, kind: &str) -> Option<&'a str> {
    item.get(name)?.get(kind)?.as_str()
}

fn stamped(item: &Value) -> Result<Stamped, StoreError> {
    let value = text(item, "value", "B").and_then(|value| STANDARD.decode(value).ok());
    let stamp = text(item, "stamp", "S");
    let (value, stamp) = value.zip(stamp).ok_or_else(foreign)?;
    Ok(Stamped {
        value,
        versionstamp: Versionstamp(stamp.to_owned()),
    })
}

fn foreign() -> StoreError {
    StoreError::refused("the table holds an item that is not this store's")
}

#[cfg(test)]
mod tests;
