//! DynamoDB's API, as much of it as the store asks for, answered in this
//! process, so the suite of every key-value store runs on every test run with
//! no network and no DynamoDB Local.
//!
//! It answers the actions, the expressions and the conditions the store sends
//! the way DynamoDB documents them, and refuses anything else as DynamoDB
//! refuses what it cannot read, so the store cannot start to send something
//! new without a test failing here. It checks each request's signature the way
//! DynamoDB does: it signs the request again with the credentials it holds,
//! and compares.

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::sync::{Mutex, PoisonError};

use lunarlight_aws::{Credentials, Signer};
use lunarlight_clock::Clock as _;
use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response};
use lunarlight_testkit::StoppedClock;
use serde_json::{Map, Value, json};

/// The most bytes an item holds, its attributes' names included.
const ITEM_MOST: usize = 400 * 1024;

/// An item, by its attributes' names.
type Item = Map<String, Value>;

/// What the model holds, and what it was asked.
#[derive(Default)]
struct State {
    /// Every item, by its partition key and its sort key.
    items: BTreeMap<(String, String), Item>,
    /// The action that fails, with the status and the error it fails with.
    failing: Option<(String, u16, String)>,
    /// How many requests were answered, and how many of those were not
    /// signed as they had to be.
    requests: usize,
    unsigned: usize,
    /// How many items its queries and scans looked at.
    read: usize,
}

/// One table in DynamoDB, in this process.
pub struct Model {
    url: String,
    table: String,
    signer: Signer,
    clock: StoppedClock,
    page: usize,
    state: Mutex<State>,
}

impl Model {
    /// Puts `value` in the item at `pk` and `sk`, as another program does.
    pub fn lay(&self, pk: &str, sk: &str, value: &[u8]) {
        let item = json!({
            "pk": {"S": pk},
            "sk": {"S": sk},
            "value": {"B": encode_base64(value)},
            "stamp": {"S": "laid"},
        });
        let item = item.as_object().cloned().unwrap_or_default();
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.items.insert((pk.to_owned(), sk.to_owned()), item);
    }

    /// The table `table` at `url`, which takes what is signed with
    /// `credentials` for `region` at the time of `clock`, and answers a query
    /// or a scan with as many items as DynamoDB fits in a megabyte, here 100.
    pub fn new(
        url: &str,
        table: &str,
        credentials: Credentials,
        region: &str,
        clock: StoppedClock,
    ) -> Self {
        Self {
            url: url.to_owned(),
            table: table.to_owned(),
            signer: Signer::new(credentials, region, "dynamodb").unwrap(),
            clock,
            page: 100,
            state: Mutex::default(),
        }
    }

    /// The same table, answering a query or a scan with `page` items at most.
    pub fn paged(self, page: usize) -> Self {
        Self { page, ..self }
    }

    /// Has `action` fail from now on with `status` and the error `kind`, or
    /// none fail where `failing` is nothing.
    pub fn failing(&self, failing: Option<(&str, u16, &str)>) {
        let failing =
            failing.map(|(action, status, kind)| (action.to_owned(), status, kind.to_owned()));
        self.state().failing = failing;
    }

    /// How many requests it answered, and how many of those were not signed
    /// as they had to be.
    pub fn asked(&self) -> (usize, usize) {
        let state = self.state();
        (state.requests, state.unsigned)
    }

    /// How many items its queries and scans looked at, which is what a table
    /// is paid for.
    pub fn read(&self) -> usize {
        self.state().read
    }

    /// How many items it holds.
    pub fn items(&self) -> usize {
        self.state().items.len()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether `request` is signed as this table signs it again.
    fn signed(&self, request: &Request) -> bool {
        let own = ["authorization", "x-amz-date", "x-amz-security-token"];
        let mut unsigned =
            Request::new(request.method, request.url.clone()).body(request.body.clone());
        for (name, value) in &request.headers {
            if !own.contains(&name.to_ascii_lowercase().as_str()) {
                unsigned = unsigned.header(name.clone(), value.clone());
            }
        }
        let again = self.signer.sign(unsigned, self.clock.now()).unwrap();
        let same = |name: &str| {
            let value = |request: &Request| {
                request
                    .headers
                    .get(name)
                    .map(|value| value.expose().to_string())
            };
            value(request) == value(&again)
        };
        own.iter().all(|name| same(name))
    }

    fn answer(&self, request: &Request) -> Response {
        let signed = self.signed(request);
        let mut state = self.state();
        state.requests += 1;
        if !signed {
            state.unsigned += 1;
            return failed(400, "InvalidSignatureException", "the signature differs");
        }
        let target = request
            .headers
            .get("x-amz-target")
            .map(|target| target.expose().to_string());
        let kind = request
            .headers
            .get("content-type")
            .map(|kind| kind.expose().to_string());
        let body = serde_json::from_slice::<Value>(&request.body).ok();
        let addressed = request.method == Method::Post && request.url.expose().as_str() == self.url;
        let (Some(target), Some("application/x-amz-json-1.0"), Some(body), true) =
            (target, kind.as_deref(), body, addressed)
        else {
            return failed(400, "SerializationException", "not a request of the API");
        };
        let Some(action) = target.strip_prefix("DynamoDB_20120810.") else {
            return failed(400, "UnknownOperationException", "no action");
        };
        if let Some((failing, status, kind)) = &state.failing
            && failing == action
        {
            // What DynamoDB says may quote what it was asked, the token too.
            return failed(*status, kind, "the request had the token");
        }
        // A transaction names the table in each of its items.
        if action == "TransactWriteItems" {
            return transacted(&mut state, &body, &self.table);
        }
        if body.get("TableName") != Some(&json!(self.table)) {
            return failed(400, "ResourceNotFoundException", "no such table");
        }
        let answered = match action {
            "GetItem" => got(&state, &body),
            "PutItem" => put(&mut state, &body),
            "DeleteItem" => deleted(&mut state, &body),
            "Query" => listed(&mut state, &body, self.page, true),
            "Scan" => listed(&mut state, &body, self.page, false),
            _ => Err(("UnknownOperationException", "the store asks for no other")),
        };
        match answered {
            Ok(answer) => Response::new(200, Headers::new(), answer.to_string()),
            Err((kind, message)) => failed(400, kind, message),
        }
    }
}

impl Http for Model {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        ready(Ok(self.answer(&request)))
    }
}

/// An error, as DynamoDB writes one, with `message`.
fn failed(status: u16, kind: &str, message: &str) -> Response {
    let body = json!({
        "__type": format!("com.amazonaws.dynamodb.v20120810#{kind}"),
        "message": message,
    });
    Response::new(status, Headers::new(), body.to_string())
}

/// Why a request is refused: the error's name, and what the model could not
/// read.
type Refused = (&'static str, &'static str);

const INVALID: &str = "ValidationException";

fn text<'a>(value: &'a Value, pointer: &str) -> Result<&'a str, Refused> {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .ok_or((INVALID, "a string is missing"))
}

/// The key `member` of `body` names, which has its partition key and its sort
/// key and nothing else.
fn key(body: &Value, member: &str) -> Result<(String, String), Refused> {
    let key = body
        .get(member)
        .and_then(Value::as_object)
        .ok_or((INVALID, "no key"))?;
    if key.len() != 2 {
        return Err((INVALID, "a key is its two attributes"));
    }
    let pk = text(body, &format!("/{member}/pk/S"))?;
    let sk = text(body, &format!("/{member}/sk/S"))?;
    Ok((pk.to_owned(), sk.to_owned()))
}

/// Whether the read asks for what was last written, which every read of the
/// store does.
fn consistent(body: &Value) -> Result<(), Refused> {
    if body.get("ConsistentRead") == Some(&json!(true)) {
        Ok(())
    } else {
        Err((INVALID, "the store reads consistently"))
    }
}

fn got(state: &State, body: &Value) -> Result<Value, Refused> {
    consistent(body)?;
    Ok(match state.items.get(&key(body, "Key")?) {
        Some(item) => json!({ "Item": item }),
        None => json!({}),
    })
}

/// The expression `member` of `body`, its every `#name` and `:value` read as
/// the attribute and the value it stands for. As DynamoDB, it refuses one that
/// is not given, and one that is given and not used by `body`'s expressions.
struct Expression<'b> {
    names: &'b Map<String, Value>,
    values: Option<&'b Map<String, Value>>,
}

impl<'b> Expression<'b> {
    fn of(body: &'b Value) -> Result<Self, Refused> {
        let names = body
            .get("ExpressionAttributeNames")
            .and_then(Value::as_object);
        let names = names.ok_or((INVALID, "an attribute is named by a placeholder"))?;
        let values = body
            .get("ExpressionAttributeValues")
            .and_then(Value::as_object);
        let used: String = [
            "ConditionExpression",
            "KeyConditionExpression",
            "ProjectionExpression",
        ]
        .iter()
        .filter_map(|member| body.get(member)?.as_str())
        .collect();
        let placeholders = names.keys().chain(values.into_iter().flat_map(Map::keys));
        for placeholder in placeholders {
            if !used.contains(placeholder.as_str()) {
                return Err((INVALID, "a placeholder is unused in expressions"));
            }
        }
        Ok(Self { names, values })
    }

    /// The attribute `#name` stands for.
    fn name(&self, placeholder: &str) -> Result<&'b str, Refused> {
        let name = self.names.get(placeholder).and_then(Value::as_str);
        name.ok_or((INVALID, "a name placeholder is not given"))
    }

    /// The value `:value` stands for.
    fn value(&self, placeholder: &str) -> Result<&'b Value, Refused> {
        let value = self.values.and_then(|values| values.get(placeholder));
        value.ok_or((INVALID, "a value placeholder is not given"))
    }
}

/// Whether the condition of `body` holds for `current`. A condition is of one
/// of the two forms the store writes: `attribute_not_exists(#a)` and `#a = :v`.
fn holds(body: &Value, current: Option<&Item>) -> Result<bool, Refused> {
    let condition = body.get("ConditionExpression").and_then(Value::as_str);
    let condition = condition.ok_or((INVALID, "a write of the store has its condition"))?;
    let expression = Expression::of(body)?;
    if let Some(absent) = condition
        .strip_prefix("attribute_not_exists(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let name = expression.name(absent)?;
        return Ok(current.is_none_or(|item| !item.contains_key(name)));
    }
    let (name, value) = condition
        .split_once(" = ")
        .ok_or((INVALID, "a condition the model does not read"))?;
    let (name, value) = (expression.name(name)?, expression.value(value)?);
    Ok(current
        .and_then(|item| item.get(name))
        .is_some_and(|held| held == value))
}

/// How many bytes `item` takes, as DynamoDB counts them.
fn size(item: &Item) -> Result<usize, Refused> {
    item.iter().try_fold(0, |size, (name, value)| {
        let held = match (value.get("S"), value.get("B")) {
            (Some(Value::String(text)), None) => text.len(),
            (None, Some(Value::String(binary))) => decode_base64(binary)
                .ok_or((INVALID, "binary is base64"))?
                .len(),
            _ => return Err((INVALID, "an attribute is a string or binary")),
        };
        Ok(size + name.len() + held)
    })
}

fn put(state: &mut State, body: &Value) -> Result<Value, Refused> {
    let item = body
        .get("Item")
        .and_then(Value::as_object)
        .ok_or((INVALID, "no item"))?;
    let at = key(
        &json!({ "Item": { "pk": item.get("pk"), "sk": item.get("sk") } }),
        "Item",
    )?;
    if size(item)? > ITEM_MOST {
        return Err((INVALID, "Item size has exceeded the maximum allowed size"));
    }
    if !holds(body, state.items.get(&at))? {
        return Err((
            "ConditionalCheckFailedException",
            "The conditional request failed",
        ));
    }
    state.items.insert(at, item.clone());
    Ok(json!({}))
}

fn deleted(state: &mut State, body: &Value) -> Result<Value, Refused> {
    let at = key(body, "Key")?;
    if !holds(body, state.items.get(&at))? {
        return Err((
            "ConditionalCheckFailedException",
            "The conditional request failed",
        ));
    }
    state.items.remove(&at);
    Ok(json!({}))
}

/// The most items DynamoDB takes in one transaction.
const TRANSACTED: usize = 100;

/// What a transaction asks of one item: the key it is at, and what it does
/// there.
struct Transacted<'b> {
    at: (String, String),
    asked: &'b Value,
    does: Does<'b>,
}

/// What a transaction does to an item whose condition holds.
enum Does<'b> {
    Put(&'b Item),
    Delete,
    /// Nothing: a `ConditionCheck` is its condition alone.
    Check,
}

/// One item of a transaction: a put or a delete of the table or a check of
/// its condition, and nothing else.
fn transacted_item<'b>(item: &'b Value, table: &str) -> Result<Transacted<'b>, Refused> {
    let item = item.as_object().ok_or((INVALID, "an item is an object"))?;
    let (kind, asked) = match (item.len(), item.iter().next()) {
        (1, Some((kind, asked))) => (kind.as_str(), asked),
        _ => return Err((INVALID, "an item is one action")),
    };
    if asked.get("TableName") != Some(&json!(table)) {
        return Err(("ResourceNotFoundException", "no such table"));
    }
    match kind {
        "Put" => {
            let put = asked.get("Item").and_then(Value::as_object);
            let put = put.ok_or((INVALID, "no item"))?;
            let at = key(
                &json!({ "Item": { "pk": put.get("pk"), "sk": put.get("sk") } }),
                "Item",
            )?;
            if size(put)? > ITEM_MOST {
                return Err((INVALID, "Item size has exceeded the maximum allowed size"));
            }
            Ok(Transacted {
                at,
                asked,
                does: Does::Put(put),
            })
        }
        "Delete" => Ok(Transacted {
            at: key(asked, "Key")?,
            asked,
            does: Does::Delete,
        }),
        "ConditionCheck" => Ok(Transacted {
            at: key(asked, "Key")?,
            asked,
            does: Does::Check,
        }),
        _ => Err((
            INVALID,
            "the store puts, deletes and checks in a transaction",
        )),
    }
}

/// A `TransactWriteItems`, made whole or not at all. As DynamoDB, it refuses
/// one of no items or of more than it takes, and one that writes an item
/// twice, and cancels one where a condition does not hold, with a reason for
/// each item in the order they were sent.
fn transacted(state: &mut State, body: &Value, table: &str) -> Response {
    let items = body.get("TransactItems").and_then(Value::as_array);
    let Some(items) = items.filter(|items| (1..=TRANSACTED).contains(&items.len())) else {
        return failed(400, INVALID, "a transaction is of 1 to 100 items");
    };
    let mut asked = Vec::with_capacity(items.len());
    for item in items {
        match transacted_item(item, table) {
            Ok(item) => asked.push(item),
            Err((kind, message)) => return failed(400, kind, message),
        }
    }
    let mut keys: Vec<&(String, String)> = asked.iter().map(|item| &item.at).collect();
    keys.sort();
    keys.dedup();
    if keys.len() != asked.len() {
        let message = "Transaction request cannot include multiple operations on one item";
        return failed(400, INVALID, message);
    }
    let mut codes = Vec::with_capacity(asked.len());
    for item in &asked {
        match holds(item.asked, state.items.get(&item.at)) {
            Ok(true) => codes.push("None"),
            Ok(false) => codes.push("ConditionalCheckFailed"),
            Err((kind, message)) => return failed(400, kind, message),
        }
    }
    if codes.contains(&"ConditionalCheckFailed") {
        let reasons: Vec<Value> = codes
            .iter()
            .map(|code| match *code {
                "None" => json!({ "Code": "None" }),
                code => json!({ "Code": code, "Message": "The conditional request failed" }),
            })
            .collect();
        let body = json!({
            "__type": "com.amazonaws.dynamodb.v20120810#TransactionCanceledException",
            "CancellationReasons": reasons,
            "message": "Transaction cancelled, the request had the token",
        });
        return Response::new(400, Headers::new(), body.to_string());
    }
    for item in asked {
        match item.does {
            Does::Put(put) => drop(state.items.insert(item.at, put.clone())),
            Does::Delete => drop(state.items.remove(&item.at)),
            Does::Check => {}
        }
    }
    Response::new(200, Headers::new(), json!({}).to_string())
}

/// The attributes a query or a scan reads of each item, where it names
/// them: a list of placeholders, each of a name.
fn projection(body: &Value) -> Result<Option<Vec<&str>>, Refused> {
    let Some(projection) = body.get("ProjectionExpression") else {
        return Ok(None);
    };
    let projection = projection
        .as_str()
        .ok_or((INVALID, "a projection is text"))?;
    let expression = Expression::of(body)?;
    let names = projection
        .split(", ")
        .map(|placeholder| expression.name(placeholder));
    Ok(Some(names.collect::<Result<_, _>>()?))
}

/// Where a scan comes to the item at `pk` and `sk`: the partitions in an order
/// that is not that of their keys, as DynamoDB's is that of a hash of them, and
/// the items of one by their sort keys.
fn scanned(pk: &str, sk: &str) -> (Vec<u8>, String) {
    (pk.bytes().rev().collect(), sk.to_owned())
}

/// The most items `body` asks to be looked at, at least one.
fn limit(body: &Value) -> Result<Option<usize>, Refused> {
    let Some(limit) = body.get("Limit") else {
        return Ok(None);
    };
    let limit = limit.as_u64().and_then(|limit| usize::try_from(limit).ok());
    let limit = limit.filter(|limit| *limit > 0);
    limit.map(Some).ok_or((INVALID, "a limit is at least one"))
}

/// A page of a query, which reads one partition from where a sort key
/// begins, or of a scan, which reads the whole table. As DynamoDB, it says
/// where it stopped wherever it stopped at the limit it was asked for, though
/// nothing may be left.
fn listed(state: &mut State, body: &Value, page: usize, query: bool) -> Result<Value, Refused> {
    consistent(body)?;
    let under = if query {
        let condition = body.get("KeyConditionExpression").and_then(Value::as_str);
        let expression = Expression::of(body)?;
        let names = (expression.name("#pk")?, expression.name("#sk")?);
        if condition != Some("#pk = :pk AND begins_with(#sk, :sk)") || names != ("pk", "sk") {
            return Err((
                INVALID,
                "a query of the store is of a partition and a prefix",
            ));
        }
        let pk = expression.value(":pk")?.get("S").and_then(Value::as_str);
        let sk = expression.value(":sk")?.get("S").and_then(Value::as_str);
        Some(pk.zip(sk).ok_or((INVALID, "a key is a string"))?)
    } else {
        None
    };
    let after = match body.get("ExclusiveStartKey") {
        Some(_) => Some(key(body, "ExclusiveStartKey")?),
        None => None,
    };
    if let (Some((pk, sk)), Some((under_pk, under_sk))) = (&after, under)
        && (pk != under_pk || !sk.starts_with(under_sk))
    {
        return Err((INVALID, "a query starts at a key it is of"));
    }
    let limit = limit(body)?;
    let mut found: Vec<(&(String, String), &Item)> = state
        .items
        .iter()
        .filter(|((pk, sk), _)| {
            under.is_none_or(|(under_pk, under_sk)| pk == under_pk && sk.starts_with(under_sk))
        })
        .filter(|((pk, sk), _)| {
            after
                .as_ref()
                .is_none_or(|(after_pk, after_sk)| scanned(pk, sk) > scanned(after_pk, after_sk))
        })
        .collect();
    found.sort_by_key(|((pk, sk), _)| scanned(pk, sk));
    let stops = limit.filter(|limit| *limit <= page && *limit <= found.len());
    let page = stops.unwrap_or(page);
    let projected = projection(body)?;
    let items: Vec<Item> = found
        .iter()
        .take(page)
        .map(|(_, item)| match &projected {
            Some(names) => item
                .iter()
                .filter(|(name, _)| names.contains(&name.as_str()))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
            None => (*item).clone(),
        })
        .collect();
    let mut answer = json!({ "Items": items, "Count": items.len() });
    if (stops.is_some() || found.len() > page)
        && let Some(((pk, sk), _)) = found.get(page - 1)
    {
        answer["LastEvaluatedKey"] = json!({ "pk": { "S": pk }, "sk": { "S": sk } });
    }
    let read = items.len();
    state.read += read;
    Ok(answer)
}
