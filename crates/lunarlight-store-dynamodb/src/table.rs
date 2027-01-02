//! A table, as a key-value store.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_aws::protocol::{JsonVersion, json_request};
use lunarlight_aws::{
    Credentials, CredentialsError, CredentialsKind, Endpoint, Provide, Signer, configured,
    configured_region, is_region, shown_endpoint,
};
use lunarlight_clock::Clock;
use lunarlight_encoding::{decode_base64, encode_base64, encode_hex};
use lunarlight_http::{Http, Response};
use lunarlight_rand::{Random, Undrawn};
use lunarlight_store::{
    Current, Cursor, Kv, MOST_KEY_BYTES, Page, PageSize, Pair, Stamped, StoreError, Together,
    Versionstamp, Write, key_held, value_held,
};
use serde_json::{Map, Value, json};

use crate::answer::{answered, cancelled};
use crate::key::{named, read, written};

/// The first label of `DynamoDB`'s host in every region, and the name it signs
/// with.
const SERVICE: &str = "dynamodb";

/// `DynamoDB`'s identifier, which the variable naming its own endpoint is made
/// from.
const SERVICE_ID: &str = "DynamoDB";

/// The most actions DynamoDB takes in one `TransactWriteItems`.
const MOST_ACTIONS: usize = 100;

/// The most bytes an item holds, its attributes' names and values together:
/// DynamoDB's 400 KB.
const MOST_ITEM: usize = 400 * 1024;

/// The most bytes of an item that are not its value: the names of its four
/// attributes, its key, which is written in up to two bytes for each of
/// its own and one more, and its versionstamp, a nonce's included, with
/// room to spare.
const MOST_KEY_AND_STAMP: usize = 2048;

/// The longest nonce a store is given, so its versionstamps fit beside the
/// longest key in the 2 KB of an item that hold both.
pub const MOST_NONCE: usize = 256;

/// Where a table is.
#[derive(Clone, PartialEq, Eq)]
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

/// Its name and region, and its endpoint by its origin alone: an endpoint
/// with a login in it is refused as the table is reached, and is not shown
/// with its password before.
impl fmt::Debug for Table {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Table")
            .field("name", &self.name)
            .field("region", &self.region)
            .field("endpoint", &self.endpoint.as_deref().map(shown_endpoint))
            .finish()
    }
}

impl Table {
    /// The table `name`, in the region and at the endpoint the variables `var`
    /// reads name, as the AWS SDKs read them: the region as
    /// [`configured_region`] reads it, `AWS_REGION` and then
    /// `AWS_DEFAULT_REGION`, and the endpoint `AWS_ENDPOINT_URL_DYNAMODB` or
    /// `AWS_ENDPOINT_URL` names where either is set.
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
        Ok(Self {
            name: name.into(),
            region: configured_region(&var).map_err(StoreError::refused)?,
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
/// A [`page`](Kv::page) of keys is one request, which reads no more items than the
/// page may hold. Under a prefix its order is that of the sort keys, byte by byte,
/// which are the parts of a key after the first, each closed by a `/`. Of the whole
/// table it is the order DynamoDB scans in: the partitions in one of its own, and
/// the keys of each by their sort keys. One request reads at most 1 MB, values
/// included, so where values are large a page holds fewer keys than it was asked for
/// and has a cursor. The last page may hold none.
///
/// A key and its value are up to 400 KB together.
///
/// Every read asks for what was last written, and every write is checked
/// against what is there. DynamoDB answers both for the region it is asked in, so
/// the table is one of two, and nothing here can see whether it is:
///
/// - One that every host reaches in one region, the same for all of them.
/// - A global table with multi-Region strong consistency (MRSC), which may be
///   reached in each of its regions.
///
/// A global table has multi-Region eventual consistency (MREC) unless it was made
/// otherwise. Reached in two regions, it lets a writer through in each: where
/// neither write has reached the other region yet, both are told that they came
/// first. So a lease has a holder in each region, and a limit, work done once
/// and a token spent once are let through in each. A read may also answer what
/// was there before a write in another region, so whoever signed out is let in.
///
/// Each write's versionstamp is drawn from the store's generator, or, for a
/// store [`with_nonce`](DynamoDbKv::with_nonce), made from the nonce it was
/// given, so that it needs none.
///
/// Each request is signed with what `P` answers as it is sent, so
/// credentials that expire are signed with until they do and the next ones
/// after: long-lived keys are a provider of themselves, and temporary ones
/// are held in a `lunarlight_aws::Kept` around the provider that answers
/// them.
pub struct DynamoDbKv<H, C, R, P = Credentials> {
    table: String,
    endpoint: Endpoint,
    /// The region each request is signed for.
    region: String,
    provider: P,
    http: H,
    clock: C,
    random: R,
    stamps: Stamps,
    /// Whether the table is in one region, where DynamoDB takes a
    /// transaction. One with multi-Region strong consistency refuses every
    /// transaction.
    transacts: bool,
}

/// How a store makes the versionstamp of each write.
enum Stamps {
    /// Drawn from its generator.
    Drawn,
    /// Its nonce, and how many versionstamps were made from it before.
    Counted {
        /// The nonce it was given.
        nonce: String,
        /// How many versionstamps every store in the process given the nonce
        /// has made.
        made: Arc<AtomicU64>,
    },
}

/// How many versionstamps have been made from each nonce in the process.
///
/// Stores given one nonce share its count, so a store made for each request
/// with the run's nonce never repeats another's versionstamp. A count is
/// never dropped: a store given the nonce after the others are gone goes on
/// from where they stopped, and a process is given few nonces.
static COUNTS: Mutex<BTreeMap<String, Arc<AtomicU64>>> = Mutex::new(BTreeMap::new());

/// The count of the versionstamps made from `nonce` in the process.
fn count_of(nonce: &str) -> Arc<AtomicU64> {
    // A count is put in whole or not at all, so a lock some thread panicked
    // holding still guards a map that is whole.
    let mut counts = COUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(counts.entry(nonce.to_owned()).or_default())
}

impl<H: Http, C: Clock, R: Random, P: Provide> DynamoDbKv<H, C, R, P> {
    /// The store in `table`, reached through `http` with the credentials
    /// `provider` answers. `clock` tells the time a request is signed at, and
    /// `random` makes the versionstamps. Long-lived [`Credentials`] are a
    /// provider.
    ///
    /// The table is one that every host reaches in the one region `table` names,
    /// or a global table with multi-Region strong consistency (MRSC). Over any
    /// other, a write that is made once is made once in each region, as
    /// [`DynamoDbKv`] says.
    ///
    /// An endpoint the table names is reached over `https://`, or over plain
    /// HTTP on this machine alone, as `lunarlight_aws::Endpoint` reads a given
    /// one; one in a private network is
    /// [`in_private_network`](Self::in_private_network).
    ///
    /// # Errors
    ///
    /// When the endpoint is not such a base URL of a host, or the region is
    /// not the name of one.
    pub fn one_region_or_mrsc(
        table: Table,
        provider: P,
        http: H,
        clock: C,
        random: R,
    ) -> Result<Self, StoreError> {
        let given = table.endpoint.as_deref();
        let endpoint = Endpoint::resolved(SERVICE, &table.region, given);
        Self::at(table, endpoint, provider, http, clock, random)
    }

    /// The same, with the endpoint the table names in a private network,
    /// which may be reached over plain HTTP at any host: a stand-in another
    /// container names, as `http://dynamodb-local:8000`. What a request
    /// carries, its session token and the values written, crosses that
    /// network in the clear, so this is the caller's own choice, and no
    /// variable makes it.
    ///
    /// # Errors
    ///
    /// As [`one_region_or_mrsc`](Self::one_region_or_mrsc)'s, but for plain
    /// HTTP to another host.
    pub fn in_private_network(
        table: Table,
        provider: P,
        http: H,
        clock: C,
        random: R,
    ) -> Result<Self, StoreError> {
        let given = table.endpoint.as_deref();
        let endpoint = Endpoint::resolved_private(SERVICE, &table.region, given);
        Self::at(table, endpoint, provider, http, clock, random)
    }

    /// The store in `table`, reached at `endpoint` where it is one.
    fn at(
        table: Table,
        endpoint: Result<Endpoint, lunarlight_aws::Error>,
        provider: P,
        http: H,
        clock: C,
        random: R,
    ) -> Result<Self, StoreError> {
        let endpoint = endpoint.map_err(StoreError::refused)?;
        if !is_region(&table.region) {
            return Err(StoreError::refused(lunarlight_aws::Error::Name));
        }
        Ok(Self {
            table: table.name,
            endpoint,
            region: table.region,
            provider,
            http,
            clock,
            random,
            stamps: Stamps::Drawn,
            transacts: false,
        })
    }

    /// The versionstamp of the next write. Each write has one of its own, so
    /// a key that is deleted and made again has another.
    fn stamp(&self) -> Result<String, StoreError> {
        match &self.stamps {
            Stamps::Drawn => {
                let stamp = self.random.bytes(16).map_err(StoreError::unavailable)?;
                Ok(encode_hex(&stamp))
            }
            Stamps::Counted { nonce, made } => {
                let counted = |made: u64| made.checked_add(1);
                let made = made.try_update(Ordering::Relaxed, Ordering::Relaxed, counted);
                let spent = "the store has made as many versionstamps as it can count";
                let made = made.map_err(|_| StoreError::refused(spent))?;
                Ok(format!("{nonce}-{made}"))
            }
        }
    }

    /// What DynamoDB answers to `action` on the table, with the members `asked` has.
    /// Nothing where a condition did not hold.
    async fn call(&self, action: &str, asked: Value) -> Result<Option<Value>, StoreError> {
        let mut body = Map::from_iter([("TableName".to_owned(), json!(self.table))]);
        body.extend(asked.as_object().cloned().unwrap_or_default());
        answered(&self.sent(action, Value::Object(body)).await?)
    }

    /// DynamoDB's response to `action`, asked with `body` as it is: an action
    /// of several items names the table in each.
    async fn sent(&self, action: &str, body: Value) -> Result<Response, StoreError> {
        let target = format!("DynamoDB_20120810.{action}");
        // What is kept may be a credential, and the protocol's body is in no log of
        // requests.
        let request = json_request(&self.endpoint, JsonVersion::V1_0, &target, body.to_string());
        let provided = self.provider.credentials().await.map_err(unprovided)?;
        let signer = Signer::new(provided.into_credentials(), &self.region, SERVICE);
        let request = signer
            .map_err(StoreError::refused)?
            .sign(request, self.clock.now());
        match self.http.send(request.map_err(StoreError::refused)?).await {
            Ok(response) => Ok(response),
            // Neither a request the policy refused nor one no client sends
            // is answered by asking again.
            Err(error) if error.unanswered().refused_before_sending() => {
                Err(StoreError::refused(error))
            }
            Err(error) => Err(StoreError::unavailable(error)),
        }
    }
}

impl<H, C, P> DynamoDbKv<H, C, Undrawn, P> {
    /// The same store, its versionstamps made from `nonce`, so that it draws
    /// nothing and needs no generator: it is made with [`Undrawn`] for one.
    ///
    /// Each versionstamp is the nonce, a `-`, and in decimal how many had
    /// been made from the nonce in this process before it. The stores of one
    /// process given one nonce count on from one count, so a process may make
    /// a store for each request with its nonce. No other process that writes
    /// the table, at the same time or later, is ever given it: two that were
    /// could give one key the same versionstamp, and a write conditional on
    /// what one of them read would land over what the other wrote. A nonce
    /// drawn once as the process starts is one, and so is an id the platform
    /// gives that process alone; a wasm instance is a process here, as its
    /// statics are its own. A drawn versionstamp holds no `-`, so a store
    /// made with a nonce and one that draws may write the same table.
    ///
    /// # Errors
    ///
    /// When `nonce` is empty, or longer than [`MOST_NONCE`] bytes.
    pub fn with_nonce(self, nonce: impl Into<String>) -> Result<Self, StoreError> {
        let nonce = nonce.into();
        if nonce.is_empty() {
            return Err(StoreError::refused("the nonce is empty"));
        }
        if nonce.len() > MOST_NONCE {
            return Err(StoreError::refused(format_args!(
                "the nonce is longer than {MOST_NONCE} bytes"
            )));
        }
        let made = count_of(&nonce);
        let stamps = Stamps::Counted { nonce, made };
        Ok(Self { stamps, ..self })
    }
}

impl<H, C, R, P> DynamoDbKv<H, C, R, P> {
    /// The same store, over a table that every host reaches in one region,
    /// so that it writes keys [together](Kv::write_together).
    ///
    /// DynamoDB makes a `TransactWriteItems` whole or not at all in one
    /// region, and a global table with multi-Region strong consistency
    /// refuses every one. Nothing here can see which the table is, so a
    /// store writes nothing together unless it is told it may.
    #[must_use]
    pub fn in_one_region(self) -> Self {
        Self {
            transacts: true,
            ..self
        }
    }
}

impl<H, C, R, P> fmt::Debug for DynamoDbKv<H, C, R, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DynamoDbKv")
            .field("table", &self.table)
            .field("region", &self.region)
            .finish_non_exhaustive()
    }
}

/// Credentials that could not be had, as the store's error: unavailable
/// where asking again later may pass, and refused otherwise.
fn unprovided(error: CredentialsError) -> StoreError {
    if error.reason() == CredentialsKind::Unavailable {
        StoreError::unavailable(error)
    } else {
        StoreError::refused(error)
    }
}

/// DynamoDB answers a read with `ConsistentRead`, which every one here asks for,
/// from all that was written before it, in one region and with multi-Region
/// strong consistency in any.
impl<H, C, R, P> Current for DynamoDbKv<H, C, R, P> {}

impl<H: Http, C: Clock, R: Random, P: Provide> Kv for DynamoDbKv<H, C, R, P> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let asked = json!({"Key": item(key)?, "ConsistentRead": true});
        if !named(key) {
            return Ok(None);
        }
        let found = self.call("GetItem", asked).await?.unwrap_or_default();
        found.get("Item").map(stamped).transpose()
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        key_held(key, MOST_KEY_BYTES)?;
        value_held(&value, self.most_value())?;
        let stamp = self.stamp()?;
        let mut item = item(key)?;
        item.insert("value".to_owned(), json!({"B": encode_base64(&value)}));
        item.insert("stamp".to_owned(), json!({"S": stamp}));
        let mut asked = expected.as_ref().map_or_else(absent, holding);
        merge(&mut asked, json!({"Item": item}));
        let set = self.call("PutItem", asked).await?;
        Ok(set.map(|_| Versionstamp(stamp)))
    }

    /// What an item holds less its key, its versionstamp and their names.
    fn most_value(&self) -> usize {
        MOST_ITEM - MOST_KEY_AND_STAMP
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let mut asked = holding(&expected);
        merge(&mut asked, json!({"Key": item(key)?}));
        if !named(key) {
            return Ok(false);
        }
        Ok(self.call("DeleteItem", asked).await?.is_some())
    }

    /// As many as one `TransactWriteItems` takes, for a store
    /// [`in_one_region`](DynamoDbKv::in_one_region), and none for one that may
    /// be over a table of several regions.
    fn together(&self) -> usize {
        if self.transacts { MOST_ACTIONS } else { 0 }
    }

    /// One `TransactWriteItems`, of a put or a delete for each write, each
    /// with the condition its own `PutItem` or `DeleteItem` has, and a
    /// `ConditionCheck` of the same condition for a key only read. DynamoDB
    /// cancels a transaction with a reason for each item, in the order they
    /// were sent, so the write whose condition did not hold is the one it
    /// names.
    async fn write_together(&self, writes: Vec<Write>) -> Result<Together, StoreError> {
        Write::checked(&writes, self.together())?;
        Write::held(&writes, MOST_KEY_BYTES, self.most_value())?;
        if writes.is_empty() {
            return Ok(Together::Written(Vec::new()));
        }
        let mut items = Vec::with_capacity(writes.len());
        let mut sent = Vec::with_capacity(writes.len());
        let mut stamps = Vec::with_capacity(writes.len());
        for (place, write) in writes.iter().enumerate() {
            // Nothing is at a key no item can have, so a write that expects
            // something there is at odds with it, and a check that expects
            // nothing holds: DynamoDB would refuse to be asked of either.
            if !named(write.key()) {
                if write.expected().is_some() {
                    let key = write.key().to_vec();
                    return Ok(Together::Moved { place, key });
                }
                stamps.push(None);
                continue;
            }
            let (action, stamp) = self.transacted(write)?;
            items.push(action);
            sent.push(place);
            stamps.push(stamp);
        }
        if items.is_empty() {
            return Ok(Together::Written(stamps));
        }
        let asked = json!({"TransactItems": items});
        let response = self.sent("TransactWriteItems", asked).await?;
        if let Some(place) = cancelled(&response)? {
            let unsent = || StoreError::unavailable("DynamoDB named a write it was not sent");
            let place = sent.get(place).copied();
            let moved = place.and_then(|place| Together::moved(&writes, place));
            return moved.ok_or_else(unsent);
        }
        // An answer of a condition that did not hold is one of a single item,
        // which this transaction is not.
        let single = || StoreError::refused("DynamoDB answered a transaction as one item");
        answered(&response)?.ok_or_else(single)?;
        Ok(Together::Written(stamps))
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        let items = self.under(prefix, json!({})).await?;
        let pairs = items.into_iter().map(|(key, item)| {
            let value = stamped(&item)?.value;
            Ok(Pair { key, value })
        });
        pairs.collect()
    }

    /// The items are read with their keys alone, so no value is sent.
    async fn keys(&self, prefix: &[String]) -> Result<Vec<Vec<String>>, StoreError> {
        let items = self.under(prefix, keys_alone()).await?;
        Ok(items.into_iter().map(|(key, _)| key).collect())
    }

    /// One query, or one scan where `prefix` is empty, of `size` items at most, so
    /// a page costs what it holds however many keys lie under the prefix.
    ///
    /// DynamoDB says where a read stopped by the key of the last item it looked at,
    /// and goes on after a key whether an item is still there. So a cursor's key is
    /// all it is asked to go on from, and no token of its own is kept. It says so
    /// too where a read stopped at its limit with nothing left to read, and the
    /// page after that one holds no key and ends the listing.
    async fn page(
        &self,
        prefix: &[String],
        after: Option<Cursor>,
        size: PageSize,
    ) -> Result<Page, StoreError> {
        let from = match &after {
            Some(cursor) => cursor.under(prefix)?,
            // The key that the prefix is comes first in its own query, and is no
            // key under it: read, it would take a place on the page, and a page
            // of one would stop at it, where no cursor stands.
            None => prefix,
        };
        if !listed(prefix) {
            return Ok(Page {
                keys: Vec::new(),
                next: None,
            });
        }
        let (action, mut asked) = listing(prefix, keys_alone())?;
        merge(&mut asked, json!({"Limit": size.get()}));
        if !from.is_empty() {
            merge(&mut asked, json!({"ExclusiveStartKey": item(from)?}));
        }
        let (items, last) = self.read(action, asked).await?;
        let next = last.map(|last| Cursor::after(prefix, &keyed(&last)?));
        Ok(Page {
            keys: items.into_iter().map(|(key, _)| key).collect(),
            next: next.transpose()?,
        })
    }
}

impl<H: Http, C: Clock, R: Random, P: Provide> DynamoDbKv<H, C, R, P> {
    /// Every item under `prefix`, longer than it, with its key, in the order
    /// DynamoDB answers them: the [`listing`] of it, read to its end, each
    /// request asked with the members of `more` as well.
    async fn under(&self, prefix: &[String], more: Value) -> Result<Vec<Keyed>, StoreError> {
        let mut items = Vec::new();
        if !listed(prefix) {
            return Ok(items);
        }
        let (action, mut asked) = listing(prefix, more)?;
        loop {
            let (found, last) = self.read(action, asked.clone()).await?;
            // The key that the prefix is starts with itself.
            items.extend(found.into_iter().filter(|(key, _)| key != prefix));
            match last {
                Some(last) => merge(&mut asked, json!({"ExclusiveStartKey": last})),
                None => return Ok(items),
            }
        }
    }

    /// What one request of a listing answers: each item with its key, and the key
    /// of the last item it looked at, where it did not read to the end.
    async fn read(
        &self,
        action: &str,
        asked: Value,
    ) -> Result<(Vec<Keyed>, Option<Value>), StoreError> {
        let mut answer = self.call(action, asked).await?.unwrap_or_default();
        let found = match answer.get_mut("Items").map(Value::take) {
            Some(Value::Array(found)) => found,
            _ => Vec::new(),
        };
        let items = found.into_iter().map(|item| Ok((keyed(&item)?, item)));
        let items = items.collect::<Result<_, _>>()?;
        Ok((items, answer.get_mut("LastEvaluatedKey").map(Value::take)))
    }
}

impl<H: Http, C: Clock, R: Random, P: Provide> DynamoDbKv<H, C, R, P> {
    /// The action of a `TransactWriteItems` that makes `write`, and the
    /// versionstamp it gives its key, where it sets one.
    fn transacted(&self, write: &Write) -> Result<(Value, Option<Versionstamp>), StoreError> {
        let table = json!({"TableName": self.table});
        match write {
            Write::Set {
                key,
                value,
                expected,
            } => {
                let stamp = self.stamp()?;
                let mut item = item(key)?;
                item.insert("value".to_owned(), json!({"B": encode_base64(value)}));
                item.insert("stamp".to_owned(), json!({"S": stamp}));
                let mut put = expected.as_ref().map_or_else(absent, holding);
                merge(&mut put, table);
                merge(&mut put, json!({"Item": item}));
                Ok((json!({"Put": put}), Some(Versionstamp(stamp))))
            }
            Write::Delete { key, expected } => {
                let mut deleted = holding(expected);
                merge(&mut deleted, table);
                merge(&mut deleted, json!({"Key": item(key)?}));
                Ok((json!({"Delete": deleted}), None))
            }
            Write::Check { key, expected } => {
                let mut checked = expected.as_ref().map_or_else(absent, holding);
                merge(&mut checked, table);
                merge(&mut checked, json!({"Key": item(key)?}));
                Ok((json!({"ConditionCheck": checked}), None))
            }
        }
    }
}

/// An item, beside the key it holds.
type Keyed = (Vec<String>, Value);

/// The request that lists the items under `prefix`, with the members of `more`: a
/// query of the partition of the prefix's first part, or a scan of the whole table
/// where it has none.
fn listing(prefix: &[String], more: Value) -> Result<(&'static str, Value), StoreError> {
    let (action, mut asked) = if prefix.is_empty() {
        ("Scan", json!({}))
    } else {
        let (first, rest) = written(prefix)?;
        let under = json!({
            "KeyConditionExpression": "#pk = :pk AND begins_with(#sk, :sk)",
            "ExpressionAttributeNames": {"#pk": "pk", "#sk": "sk"},
            "ExpressionAttributeValues": {":pk": {"S": first}, ":sk": {"S": rest}},
        });
        ("Query", under)
    };
    merge(&mut asked, json!({"ConsistentRead": true}));
    merge(&mut asked, more);
    Ok((action, asked))
}

/// Whether there can be an item under `prefix`, the whole table where it has no
/// parts.
fn listed(prefix: &[String]) -> bool {
    prefix.is_empty() || named(prefix)
}

/// What has a listing answer its items' keys and nothing else of them.
fn keys_alone() -> Value {
    json!({
        "ProjectionExpression": "#pk, #sk",
        "ExpressionAttributeNames": {"#pk": "pk", "#sk": "sk"},
    })
}

/// The key that `item`, or the key of one, holds.
fn keyed(item: &Value) -> Result<Vec<String>, StoreError> {
    let key = text(item, "pk", "S").zip(text(item, "sk", "S"));
    key.and_then(|(first, rest)| read(first, rest))
        .ok_or_else(foreign)
}

/// The key of the item that holds `key`.
fn item(key: &[String]) -> Result<Map<String, Value>, StoreError> {
    let (first, rest) = written(key)?;
    let attributes = [("pk", first), ("sk", rest)];
    let attributes = attributes.map(|(name, text)| (name.to_owned(), json!({"S": text})));
    Ok(attributes.into_iter().collect())
}

// Each expression names its attributes through placeholders, so that no name
// DynamoDB reserves can break one.

/// The condition that no item is at the key.
fn absent() -> Value {
    json!({
        "ConditionExpression": "attribute_not_exists(#pk)",
        "ExpressionAttributeNames": {"#pk": "pk"},
    })
}

/// The condition that an item is at `expected`.
fn holding(expected: &Versionstamp) -> Value {
    json!({
        "ConditionExpression": "#stamp = :stamp",
        "ExpressionAttributeNames": {"#stamp": "stamp"},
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

/// The value of `item`, and its versionstamp.
fn stamped(item: &Value) -> Result<Stamped, StoreError> {
    let value = text(item, "value", "B").and_then(decode_base64);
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
