//! A table, as a key-value store.

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_aws::{Credentials, Endpoint, REGION, Signer, configured};
use lunarlight_clock::Clock;
use lunarlight_http::{Http, Method, Request, UnansweredKind};
use lunarlight_rand::Random;
use lunarlight_secret::SecretText;
use lunarlight_store::{Kv, Pair, Stamped, StoreError, Versionstamp};
use serde_json::{Map, Value, json};

use crate::answer::answered;
use crate::key::{read, written};
use crate::layout::{Condition, Layout, counted};

/// The first label of `DynamoDB`'s host in every region, and the name it signs
/// with.
const SERVICE: &str = "dynamodb";

/// `DynamoDB`'s identifier, which the variable naming its own endpoint is made
/// from.
const SERVICE_ID: &str = "DynamoDB";

/// The versionstamp of a write, with the attributes that keep it.
type Next = (Versionstamp, Map<String, Value>);

/// Where a table is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// Its name.
    pub name: String,
    /// Its region, such as `eu-west-1`. The region's own endpoint is in its
    /// partition: `amazonaws.com.cn` for `cn-north-1`.
    pub region: String,
    /// The base URL DynamoDB is reached at, where that is not the region's own: a
    /// local one, or one of a private network. Requests go to its path.
    pub endpoint: Option<String>,
}

impl Table {
    /// The table `name`, in the region and at the endpoint the variables `var`
    /// reads name, as the AWS SDKs read them: `AWS_REGION`, then
    /// `AWS_ENDPOINT_URL_DYNAMODB` or `AWS_ENDPOINT_URL` where either is set.
    ///
    /// `var` is handed in, so this reads no environment of its own: pass
    /// `|name| std::env::var(name).ok()` for the process's.
    ///
    /// # Errors
    ///
    /// When no region is set.
    pub fn configured(
        name: impl Into<String>,
        var: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, StoreError> {
        let region = var(REGION).filter(|region| !region.is_empty());
        let unset = || StoreError::refused(format_args!("{REGION} is not set"));
        Ok(Self {
            name: name.into(),
            region: region.ok_or_else(unset)?,
            endpoint: configured(SERVICE_ID, &var),
        })
    }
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
///
/// A table that another program writes as well is read in its own [`Layout`],
/// which [`laid_out`](Self::laid_out) takes: other names for the attributes,
/// and a versionstamp that is an epoch and a count of writes.
pub struct DynamoDb<H, C, R> {
    table: String,
    url: String,
    signer: Signer,
    http: H,
    clock: C,
    random: R,
    layout: Layout,
}

impl<H: Http, C: Clock, R: Random> DynamoDb<H, C, R> {
    /// The store in `table`, reached through `http`. `clock` tells the time a
    /// request is signed at, and `random` makes the versionstamps.
    ///
    /// # Errors
    ///
    /// When the region is not the name of one, or the endpoint is not a base
    /// URL of a host.
    pub fn new(
        table: Table,
        credentials: Credentials,
        http: H,
        clock: C,
        random: R,
    ) -> Result<Self, StoreError> {
        let given = table.endpoint.as_deref();
        let endpoint = Endpoint::resolved(SERVICE, &table.region, given);
        let endpoint = endpoint.map_err(StoreError::refused)?;
        let signer = Signer::new(credentials, &table.region, SERVICE);
        Ok(Self {
            table: table.name,
            url: endpoint.at("/"),
            signer: signer.map_err(StoreError::refused)?,
            http,
            clock,
            random,
            layout: Layout::default(),
        })
    }

    /// The same store, in a table whose attributes are named, and whose writes
    /// are held to what was read, as `layout` says.
    ///
    /// # Errors
    ///
    /// When an attribute has no name, or two have one.
    pub fn laid_out(self, layout: Layout) -> Result<Self, StoreError> {
        Ok(Self {
            layout: layout.checked()?,
            ..self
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
        let request = self.signer.sign(request, self.clock.now());
        match self.http.send(request.map_err(StoreError::refused)?).await {
            Ok(response) => answered(&response),
            Err(error) if error.unanswered() == UnansweredKind::Refused => {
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
            .field("region", &self.signer.region())
            .finish_non_exhaustive()
    }
}

impl<H: Http, C: Clock, R: Random> DynamoDb<H, C, R> {
    /// The key of the item that holds `key`.
    fn item(&self, key: &[String]) -> Result<Map<String, Value>, StoreError> {
        let (first, rest) = written(key)?;
        let layout = &self.layout;
        let attributes = [(&layout.partition, first), (&layout.sort, rest)];
        let attributes = attributes.map(|(name, text)| (name.clone(), json!({"S": text})));
        Ok(attributes.into_iter().collect())
    }

    /// The condition that no item is at the key.
    fn absent(&self) -> Value {
        json!({
            "ConditionExpression": "attribute_not_exists(#pk)",
            "ExpressionAttributeNames": {"#pk": self.layout.partition},
        })
    }

    /// The condition that an item is at `expected`, where that is a
    /// versionstamp an item may have.
    fn holding(&self, expected: &Versionstamp) -> Option<Value> {
        Some(match &self.layout.condition {
            Condition::Stamp(stamp) => json!({
                "ConditionExpression": "#stamp = :stamp",
                "ExpressionAttributeNames": {"#stamp": stamp},
                "ExpressionAttributeValues": {":stamp": {"S": expected.0}},
            }),
            Condition::Counted { epoch, count } => {
                let (held, n) = counted(&expected.0)?;
                json!({
                    "ConditionExpression": "#epoch = :epoch AND #count = :count",
                    "ExpressionAttributeNames": {"#epoch": epoch, "#count": count},
                    "ExpressionAttributeValues": {
                        ":epoch": {"S": held},
                        ":count": {"N": n.to_string()},
                    },
                })
            }
        })
    }

    /// The versionstamp of a write that expects `expected`, with the attributes
    /// that keep it, or nothing where no item has `expected`.
    fn next(&self, expected: Option<&Versionstamp>) -> Result<Option<Next>, StoreError> {
        // Drawn for each write, or each item, so a key that is deleted and made
        // again has another.
        let drawn = || {
            let drawn = self.random.bytes(16).map_err(StoreError::unavailable)?;
            Ok::<_, StoreError>(base16ct::lower::encode_string(&drawn))
        };
        Ok(Some(match &self.layout.condition {
            Condition::Stamp(stamp) => {
                let drawn = drawn()?;
                let kept = Map::from_iter([(stamp.clone(), json!({"S": drawn}))]);
                (Versionstamp(drawn), kept)
            }
            Condition::Counted { epoch, count } => {
                let (held, n) = match expected {
                    None => (drawn()?, 1),
                    Some(expected) => {
                        let Some((held, n)) = counted(&expected.0) else {
                            return Ok(None);
                        };
                        let more =
                            || StoreError::refused("an item was written as often as it can be");
                        (held.to_owned(), n.checked_add(1).ok_or_else(more)?)
                    }
                };
                let kept = Map::from_iter([
                    (epoch.clone(), json!({"S": held})),
                    (count.clone(), json!({"N": n.to_string()})),
                ]);
                (Versionstamp(format!("{held}.{n}")), kept)
            }
        }))
    }

    /// The value of `item`, and its versionstamp.
    fn stamped(&self, item: &Value) -> Result<Stamped, StoreError> {
        let value = text(item, &self.layout.value, "B");
        let value = value.and_then(|value| STANDARD.decode(value).ok());
        let stamp = match &self.layout.condition {
            Condition::Stamp(stamp) => text(item, stamp, "S").map(str::to_owned),
            Condition::Counted { epoch, count } => {
                let epoch = text(item, epoch, "S");
                let count = text(item, count, "N");
                epoch
                    .zip(count)
                    .map(|(epoch, count)| format!("{epoch}.{count}"))
            }
        };
        let (value, stamp) = value.zip(stamp).ok_or_else(foreign)?;
        Ok(Stamped {
            value,
            versionstamp: Versionstamp(stamp),
        })
    }
}

impl<H: Http, C: Clock, R: Random> Kv for DynamoDb<H, C, R> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let asked = json!({"Key": self.item(key)?, "ConsistentRead": true});
        let found = self.call("GetItem", asked).await?.unwrap_or_default();
        found.get("Item").map(|item| self.stamped(item)).transpose()
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let Some((stamp, kept)) = self.next(expected.as_ref())? else {
            return Ok(None);
        };
        let condition = match &expected {
            Some(expected) => self.holding(expected),
            None => Some(self.absent()),
        };
        let Some(mut asked) = condition else {
            return Ok(None);
        };
        let mut item = self.item(key)?;
        item.insert(
            self.layout.value.clone(),
            json!({"B": STANDARD.encode(value)}),
        );
        item.extend(kept);
        merge(&mut asked, json!({"Item": item}));
        let set = self.call("PutItem", asked).await?;
        Ok(set.map(|_| stamp))
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let Some(mut asked) = self.holding(&expected) else {
            return Ok(false);
        };
        merge(&mut asked, json!({"Key": self.item(key)?}));
        Ok(self.call("DeleteItem", asked).await?.is_some())
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let layout = &self.layout;
        let (action, mut asked) = if prefix.is_empty() {
            ("Scan", json!({}))
        } else {
            let (first, rest) = written(prefix)?;
            let under = json!({
                "KeyConditionExpression": "#pk = :pk AND begins_with(#sk, :sk)",
                "ExpressionAttributeNames": {"#pk": layout.partition, "#sk": layout.sort},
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
                let key = text(item, &layout.partition, "S").zip(text(item, &layout.sort, "S"));
                let key = key
                    .and_then(|(first, rest)| read(first, rest))
                    .ok_or_else(foreign)?;
                let value = self.stamped(item)?.value;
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

fn foreign() -> StoreError {
    StoreError::refused("the table holds an item that is not this store's")
}

#[cfg(test)]
mod tests;
