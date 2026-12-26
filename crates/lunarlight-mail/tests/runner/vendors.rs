//! The cases of `vendors/`: a provider's request, its answer read, and a
//! message sent through providers in turn.

use lunarlight_http::{Headers, HttpError, IdempotencyKey, Request, Response, UnansweredKind};
use lunarlight_mail::Message;
use lunarlight_mail::vendors::{Api, Error, Extras, InTurn, Next, Outcome, Provider};
use lunarlight_secret::Secret;
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};

use super::{letter, parsed};

/// What an API is set to: a provider, and the options a case may set.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Setting {
    provider: String,
    credential: Option<String>,
    base: Option<String>,
    domain: Option<String>,
    user: Option<String>,
    agent: Option<String>,
    most: Option<usize>,
    stream: Option<String>,
    configuration_set: Option<String>,
    #[serde(default)]
    require_tls: bool,
    tracking: Option<bool>,
}

/// What a request carries beside the message.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Beside {
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    metadata: Vec<(String, String)>,
    idempotency_key: Option<String>,
    thread: Option<String>,
}

/// A provider's answer, as a case writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answered {
    status: u16,
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// What came of a request in turn: an answer, or none, as far as it got.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Came {
    Answered(Answered),
    Unanswered { unanswered: String },
}

/// The rest of a case in turn, beside its message and its extras.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Turn {
    apis: Vec<Setting>,
    answers: Vec<Came>,
    #[serde(default)]
    at_most_once: bool,
}

/// Why a request case is refused: by the crate, or for a header of the
/// request it made that no client sends.
type Refused = lunarlight_testkit::vectors::Refused<Error>;

/// `input` split into the members named `names` and the rest.
fn split(input: Json, names: &[&str]) -> (Json, Json) {
    let Json::Object(mut rest) = input else {
        panic!("an input is an object");
    };
    let picked: Map<String, Json> = names
        .iter()
        .filter_map(|name| rest.remove(*name).map(|value| ((*name).to_owned(), value)))
        .collect();
    (Json::Object(picked), Json::Object(rest))
}

/// `input`'s message, and the extras beside it, split from the rest.
fn letter_of(input: Json) -> (Result<Message, lunarlight_mail::Error>, Extras, Json) {
    let (mut beside, rest) = split(
        input,
        &["message", "tags", "metadata", "idempotency_key", "thread"],
    );
    let message = beside
        .as_object_mut()
        .and_then(|beside| beside.remove("message"))
        .expect("a message");
    let beside: Beside = parsed(beside);
    let mut extras = Extras::new();
    for tag in &beside.tags {
        extras = extras.tag(tag);
    }
    for (key, value) in &beside.metadata {
        extras = extras.metadata(key, value);
    }
    if let Some(key) = &beside.idempotency_key {
        extras = extras.idempotent(&IdempotencyKey::new(key).unwrap());
    }
    if let Some(thread) = &beside.thread {
        extras = extras.thread(thread);
    }
    (letter(parsed(message)), extras, rest)
}

/// The API of `provider` as made with its credential, domain and user.
fn made(
    provider: &str,
    credential: Option<&str>,
    domain: Option<&str>,
    user: Option<&str>,
) -> Result<Api, Error> {
    let key = || Secret::named("CREDENTIAL", credential.unwrap_or("test-key").to_owned());
    match provider {
        "postmark" => Api::postmark(key()),
        "resend" => Api::resend(key()),
        "mailgun" => Api::mailgun(domain.unwrap_or("mg.example.org"), &key()),
        "graph" => match user {
            Some(user) => Api::graph(user, key()),
            None => Api::graph_me(key()),
        },
        "gmail" => match user {
            Some(user) => Api::gmail(user, key()),
            None => Api::gmail_me(key()),
        },
        "ses" => Api::ses("https://email.us-east-1.amazonaws.com"),
        other => panic!("no provider {other}"),
    }
}

/// The API `setting` names, with every option it sets.
fn configured(setting: &Setting) -> Result<Api, Error> {
    let mut api = made(
        &setting.provider,
        setting.credential.as_deref(),
        setting.domain.as_deref(),
        setting.user.as_deref(),
    )?;
    if let Some(base) = &setting.base {
        api = api.at(base)?;
    }
    if let Some(agent) = &setting.agent {
        api = api.identified(agent);
    }
    if let Some(most) = setting.most {
        api = api.most(most);
    }
    if let Some(stream) = &setting.stream {
        api = api.stream(stream);
    }
    if let Some(set) = &setting.configuration_set {
        api = api.configuration_set(set);
    }
    if setting.require_tls {
        api = api.requiring_tls();
    }
    if let Some(on) = setting.tracking {
        api = api.tracking(on);
    }
    Ok(api)
}

fn request(setting: &Setting, message: &Message, extras: &Extras) -> Result<Json, Refused> {
    written(configured(setting)?.request(message, extras)?)
}

/// `request` as a vector expects it, where a client sends it.
fn written(request: Request) -> Result<Json, Refused> {
    let request = Refused::sendable(request)?;
    let headers: Vec<String> = request
        .headers
        .iter()
        .map(|(name, value)| format!("{name}: {}", value.expose().as_str()))
        .collect();
    let json = request
        .headers
        .get("content-type")
        .is_some_and(|kind| kind.expose().as_str() == "application/json");
    let body = if json {
        serde_json::from_slice(&request.body).unwrap()
    } else {
        json!(String::from_utf8(request.body.clone()).unwrap())
    };
    Ok(json!({
        "method": request.method.as_str(),
        "url": request.url.expose().as_str(),
        "headers": headers,
        "body": body,
        "repeatable": request.repeatable,
    }))
}

fn response(answered: Answered) -> Response {
    Response {
        status: answered.status,
        headers: Headers::received(answered.headers),
        body: answered.body.map(String::into_bytes),
        most: Request::MOST,
    }
}

fn read(input: Json) -> Result<Json, Error> {
    let (provider, rest) = split(input, &["provider"]);
    let provider: String = parsed(provider["provider"].clone());
    let sent = made(&provider, None, None, None)?.read(&response(parsed(rest)))?;
    let mut read = json!({ "id": sent.id() });
    if let Some(thread) = sent.thread() {
        read["thread"] = json!(thread);
    }
    Ok(read)
}

/// The turn a case asks for, carried out with its answers in order: the URL
/// of each request, and what came of it.
fn turned(turn: Turn, message: &Message, extras: &Extras) -> Json {
    let apis: Vec<Api> = turn
        .apis
        .iter()
        .map(|setting| configured(setting).unwrap())
        .collect();
    let mut answers = turn.answers.into_iter();
    let mut asked = Vec::new();
    let mut started = InTurn::new(&apis, message, extras);
    if turn.at_most_once {
        started = started.at_most_once();
    }
    let mut next = started.first();
    let outcome: Outcome = loop {
        next = match next {
            Next::Send(request, waiting) => {
                asked.push(request.url.expose().as_str().to_owned());
                match answers.next().expect("an answer for each request") {
                    Came::Answered(answered) => waiting.answered(&response(answered)),
                    Came::Unanswered { unanswered } => {
                        let how = UnansweredKind::ALL
                            .into_iter()
                            .find(|how| how.name() == unanswered)
                            .expect("a kind of unanswered");
                        waiting.unanswered(HttpError::new(how, &request.url, "nothing answered"))
                    }
                }
            }
            Next::Done(outcome) => break outcome,
        };
    };
    assert!(answers.next().is_none(), "every answer is used");
    let refusals: Vec<Json> = outcome
        .refusals()
        .iter()
        .map(|error| {
            let mut refusal = refused(error);
            refusal["provider"] = json!(error.provider().name());
            if let Some(how) = error.unanswered() {
                refusal["unanswered"] = json!(how.name());
            }
            refusal
        })
        .collect();
    json!({
        "asked": asked,
        "sent": outcome.sent().map(|sent| json!({
            "provider": sent.provider().name(),
            "id": sent.id(),
        })),
        "refusals": refusals,
        "perhaps_sent": outcome.perhaps_sent().map(Provider::name).collect::<Vec<_>>(),
    })
}

/// An error as a vector expects it: its kind, and the places it names.
fn refused(error: &Error) -> Json {
    let mut expected = json!({ "error": error.kind() });
    if let Some(status) = error.status() {
        expected["status"] = json!(status);
    }
    if let Some(code) = error.code() {
        expected["code"] = json!(code);
    }
    if let Some(wait) = error.retry_after() {
        expected["wait_ms"] = json!(u64::try_from(wait.as_millis()).unwrap());
    }
    if let Some((count, most)) = error.sizes() {
        expected["count"] = json!(count);
        expected["most"] = json!(most);
    }
    expected
}

/// A `vendors/request/` case's answer: the request, or its refusal. A
/// message whose parts are refused is no request: its own kind is the
/// answer, as a `message/` case's is.
pub(super) fn request_case(input: Json) -> Json {
    match letter_of(input) {
        (Ok(message), extras, setting) => finished(request(&parsed(setting), &message, &extras)),
        (Err(refused), ..) => json!({ "error": refused.kind() }),
    }
}

/// A `vendors/answer/` case's answer: what the provider's answer is read
/// as.
pub(super) fn answer_case(input: Json) -> Json {
    finished(read(input).map_err(Refused::Crate))
}

/// A `vendors/message-id/request/` case's answer: the request asking for
/// the `Message-ID` of the message sent as `id`, or its refusal.
pub(super) fn message_id_request_case(input: Json) -> Json {
    let (id, setting) = split(input, &["id"]);
    let id: String = parsed(id["id"].clone());
    finished(
        configured(&parsed(setting))
            .and_then(|api| api.message_id_request(&id))
            .map_err(Refused::Crate)
            .and_then(written),
    )
}

/// A `vendors/message-id/answer/` case's answer: the `Message-ID` the
/// provider's answer names, or its refusal.
pub(super) fn message_id_answer_case(input: Json) -> Json {
    let (setting, rest) = split(input, &["provider", "most"]);
    let read = configured(&parsed(setting))
        .and_then(|api| api.read_message_id(&response(parsed(rest))))
        .map(|id| json!({ "message_id": id.map(|id| id.to_string()) }));
    finished(read.map_err(Refused::Crate))
}

/// A `vendors/turn/` case's answer: what came of the turn.
pub(super) fn turn_case(input: Json) -> Json {
    let (message, extras, turn) = letter_of(input);
    finished(Ok(turned(parsed(turn), &message.unwrap(), &extras)))
}

/// `answer` as a vector expects it: `ok` and the answer, or the refusal.
fn finished(answer: Result<Json, Refused>) -> Json {
    match answer {
        Ok(answer) => json!({ "ok": answer }),
        Err(refusal) => refusal.answer(|error| refused(&error)),
    }
}
