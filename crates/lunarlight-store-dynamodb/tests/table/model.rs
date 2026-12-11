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

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_aws::{Credentials, Signer};
use lunarlight_clock::Clock as _;
use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response};
use lunarlight_testkit::FakeClock;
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
}

/// One table in DynamoDB, in this process.
pub struct Model {
    url: String,
    table: String,
    signer: Signer,
    clock: FakeClock,
    page: usize,
    /// The names of its partition key and its sort key.
    keys: (String, String),
    state: Mutex<State>,
}

impl Model {
    /// The table `table` at `url`, which takes what is signed with
    /// `credentials` for `region` at the time of `clock`, and answers a query
    /// or a scan with as many items as DynamoDB fits in a megabyte, here 100.
    pub fn new(
        url: &str,
        table: &str,
        credentials: Credentials,
        region: &str,
        clock: FakeClock,
    ) -> Self {
        Self {
            url: url.to_owned(),
            table: table.to_owned(),
            signer: Signer::new(credentials, region, "dynamodb").unwrap(),
            clock,
            page: 100,
            keys: ("pk".to_owned(), "sk".to_owned()),
            state: Mutex::default(),
        }
    }

    /// The same table, answering a query or a scan with `page` items at most.
    pub fn paged(self, page: usize) -> Self {
        Self { page, ..self }
    }

    /// The same table, whose partition key and sort key have these names.
    pub fn keyed(self, partition: &str, sort: &str) -> Self {
        let keys = (partition.to_owned(), sort.to_owned());
        Self { keys, ..self }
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
        if body.get("TableName") != Some(&json!(self.table)) {
            return failed(400, "ResourceNotFoundException", "no such table");
        }
        let keys = &self.keys;
        let answered = match action {
            "GetItem" => got(&state, &body, keys),
            "PutItem" => put(&mut state, &body, keys),
            "DeleteItem" => deleted(&mut state, &body, keys),
            "Query" => listed(&state, &body, keys, self.page, true),
            "Scan" => listed(&state, &body, keys, self.page, false),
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

/// The names of a table's partition key and its sort key.
type Keys = (String, String);

/// The key `member` of `body` names, which has its partition key and its sort
/// key and nothing else.
fn key(body: &Value, member: &str, (partition, sort): &Keys) -> Result<(String, String), Refused> {
    let key = body
        .get(member)
        .and_then(Value::as_object)
        .ok_or((INVALID, "no key"))?;
    if key.len() != 2 {
        return Err((INVALID, "a key is its two attributes"));
    }
    let pk = text(body, &format!("/{member}/{partition}/S"))?;
    let sk = text(body, &format!("/{member}/{sort}/S"))?;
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

fn got(state: &State, body: &Value, keys: &Keys) -> Result<Value, Refused> {
    consistent(body)?;
    Ok(match state.items.get(&key(body, "Key", keys)?) {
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
        let used: String = ["ConditionExpression", "KeyConditionExpression"]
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

/// Whether two attribute values are equal as DynamoDB compares them: a number
/// by what it counts.
fn equal(one: &Value, other: &Value) -> bool {
    let number = |value: &Value| value.get("N")?.as_str()?.parse::<u128>().ok();
    match (number(one), number(other)) {
        (Some(one), Some(other)) => one == other,
        _ => one == other,
    }
}

/// Whether the condition of `body` holds for `current`. A condition is of the
/// two forms the store writes, joined by `AND`: `attribute_not_exists(#a)` and
/// `#a = :v`.
fn holds(body: &Value, current: Option<&Item>) -> Result<bool, Refused> {
    let condition = body.get("ConditionExpression").and_then(Value::as_str);
    let condition = condition.ok_or((INVALID, "a write of the store has its condition"))?;
    let expression = Expression::of(body)?;
    let mut holds = true;
    for term in condition.split(" AND ") {
        let held = if let Some(absent) = term
            .strip_prefix("attribute_not_exists(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            let name = expression.name(absent)?;
            current.is_none_or(|item| !item.contains_key(name))
        } else {
            let (name, value) = term
                .split_once(" = ")
                .ok_or((INVALID, "a condition the model does not read"))?;
            let (name, value) = (expression.name(name)?, expression.value(value)?);
            current
                .and_then(|item| item.get(name))
                .is_some_and(|held| equal(held, value))
        };
        holds &= held;
    }
    Ok(holds)
}

/// How many bytes `item` takes, as DynamoDB counts them.
fn size(item: &Item) -> Result<usize, Refused> {
    item.iter().try_fold(0, |size, (name, value)| {
        let held = match (value.get("S"), value.get("B"), value.get("N")) {
            (Some(Value::String(text)), None, None) => text.len(),
            (None, Some(Value::String(binary)), None) => STANDARD
                .decode(binary)
                .map_err(|_| (INVALID, "binary is base64"))?
                .len(),
            (None, None, Some(Value::String(number))) => number.len(),
            _ => return Err((INVALID, "an attribute is a string, binary or a number")),
        };
        Ok(size + name.len() + held)
    })
}

fn put(state: &mut State, body: &Value, keys: &Keys) -> Result<Value, Refused> {
    let (partition, sort) = keys;
    let item = body
        .get("Item")
        .and_then(Value::as_object)
        .ok_or((INVALID, "no item"))?;
    let at = json!({ "Item": { partition: item.get(partition), sort: item.get(sort) } });
    let at = key(&at, "Item", keys)?;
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

fn deleted(state: &mut State, body: &Value, keys: &Keys) -> Result<Value, Refused> {
    let at = key(body, "Key", keys)?;
    if !holds(body, state.items.get(&at))? {
        return Err((
            "ConditionalCheckFailedException",
            "The conditional request failed",
        ));
    }
    state.items.remove(&at);
    Ok(json!({}))
}

/// A page of a query, which reads one partition from where a sort key
/// begins, or of a scan, which reads the whole table.
fn listed(
    state: &State,
    body: &Value,
    keys: &Keys,
    page: usize,
    query: bool,
) -> Result<Value, Refused> {
    consistent(body)?;
    let under = if query {
        let condition = body.get("KeyConditionExpression").and_then(Value::as_str);
        let expression = Expression::of(body)?;
        let names = (expression.name("#pk")?, expression.name("#sk")?);
        if condition != Some("#pk = :pk AND begins_with(#sk, :sk)")
            || names != (keys.0.as_str(), keys.1.as_str())
        {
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
        Some(_) => Some(key(body, "ExclusiveStartKey", keys)?),
        None => None,
    };
    let found: Vec<(&(String, String), &Item)> = state
        .items
        .iter()
        .filter(|((pk, sk), _)| {
            under.is_none_or(|(under_pk, under_sk)| pk == under_pk && sk.starts_with(under_sk))
        })
        .filter(|(at, _)| after.as_ref().is_none_or(|after| *at > after))
        .collect();
    let items: Vec<&Item> = found.iter().take(page).map(|(_, item)| *item).collect();
    let mut answer = json!({ "Items": items, "Count": items.len() });
    if found.len() > page
        && let Some(((pk, sk), _)) = found.get(page - 1)
    {
        let (partition, sort) = keys;
        answer["LastEvaluatedKey"] = json!({ partition: { "S": pk }, sort: { "S": sk } });
    }
    Ok(answer)
}
