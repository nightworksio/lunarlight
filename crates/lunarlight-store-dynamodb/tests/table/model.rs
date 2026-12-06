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
        let answered = match action {
            "GetItem" => got(&state, &body),
            "PutItem" => put(&mut state, &body),
            "DeleteItem" => deleted(&mut state, &body),
            "Query" => listed(&state, &body, self.page, true),
            "Scan" => listed(&state, &body, self.page, false),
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

/// Whether the condition of `body` holds for `current`. Only the two the store
/// writes are read.
fn holds(body: &Value, current: Option<&Item>) -> Result<bool, Refused> {
    match body.get("ConditionExpression").and_then(Value::as_str) {
        Some("attribute_not_exists(pk)") => Ok(current.is_none()),
        Some("stamp = :stamp") => {
            let expected = text(body, "/ExpressionAttributeValues/:stamp/S")?;
            let held = current.and_then(|item| item.get("stamp")?.get("S")?.as_str());
            Ok(held == Some(expected))
        }
        _ => Err((INVALID, "a write of the store has its condition")),
    }
}

/// How many bytes `item` takes, as DynamoDB counts them.
fn size(item: &Item) -> Result<usize, Refused> {
    item.iter().try_fold(0, |size, (name, value)| {
        let held = match (value.get("S"), value.get("B")) {
            (Some(Value::String(text)), None) => text.len(),
            (None, Some(Value::String(binary))) => STANDARD
                .decode(binary)
                .map_err(|_| (INVALID, "binary is base64"))?
                .len(),
            _ => return Err((INVALID, "an attribute is a string or binary")),
        };
        Ok(size + name.len() + held)
    })
}

fn put(state: &mut State, body: &Value) -> Result<Value, Refused> {
    let at = key(
        &json!({ "Item": { "pk": body.pointer("/Item/pk"), "sk": body.pointer("/Item/sk") } }),
        "Item",
    )?;
    let item = body
        .get("Item")
        .and_then(Value::as_object)
        .ok_or((INVALID, "no item"))?;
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

/// A page of a query, which reads one partition from where a sort key
/// begins, or of a scan, which reads the whole table.
fn listed(state: &State, body: &Value, page: usize, query: bool) -> Result<Value, Refused> {
    consistent(body)?;
    let under = if query {
        let condition = body.get("KeyConditionExpression").and_then(Value::as_str);
        if condition != Some("pk = :pk AND begins_with(sk, :sk)") {
            return Err((
                INVALID,
                "a query of the store is of a partition and a prefix",
            ));
        }
        let pk = text(body, "/ExpressionAttributeValues/:pk/S")?;
        let sk = text(body, "/ExpressionAttributeValues/:sk/S")?;
        Some((pk, sk))
    } else {
        None
    };
    let after = match body.get("ExclusiveStartKey") {
        Some(_) => Some(key(body, "ExclusiveStartKey")?),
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
        answer["LastEvaluatedKey"] = json!({ "pk": { "S": pk }, "sk": { "S": sk } });
    }
    Ok(answer)
}
