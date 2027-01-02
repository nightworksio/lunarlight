//! Notes kept in a key-value store and served as JSON: the application,
//! which every host hands a store of its own, and which the tests run over
//! one in memory, with no server.
//!
//! It is the same file on every host. What a host gives it, and how the
//! host serves it, is `host`'s.

use std::error::Error;
use std::sync::Arc;

use http::StatusCode;
use http::request::Parts;
use lunarlight_contract::Operation;
use lunarlight_moth::{Answer, Answered, App, Group, Holds, Json, Part, before_fn};
use lunarlight_moth_contract::{AppContract, Valid};
use lunarlight_store::{DynKv, Kv, Pair};
use lunarlight_typed::{Typed, Types};
use serde::{Deserialize, Serialize};

/// The store this host gives the application, and how it serves it.
pub mod host;

/// The contract's title.
const NAME: &str = "field-notes";

/// The first part of the key each note is kept under; its number is the
/// second.
const NOTES: &str = "notes";

/// The key the number of the last note is kept under.
const COUNT: &str = "count";

/// How often a note asks for its number again where another note took it
/// first.
const TRIES: usize = 8;

/// The answer where the store failed: the server's fault, and the client
/// is told nothing more of it.
const FAILED: StatusCode = StatusCode::INTERNAL_SERVER_ERROR;

/// The store every handler asks, whichever one the host gave.
pub type Store = Arc<dyn DynKv + Send>;

/// What the handlers use: the store.
pub struct Context {
    notes: Store,
}

impl Holds<Store> for Context {
    fn part(&self) -> Store {
        Arc::clone(&self.notes)
    }
}

/// A note, as a client reads it.
#[derive(Serialize)]
pub struct Note {
    /// The number the store counted it as.
    pub id: u64,
    /// What it says.
    pub text: String,
}

impl Typed for Note {
    const NAME: &str = "Note";
    const SCHEMA: &str = r#"{"type": "object", "properties": {"id": {"type": "integer"}, "text": {"type": "string"}}, "required": ["id", "text"]}"#;
}

/// The notes a client lists.
#[derive(Serialize)]
pub struct Notes {
    /// Each note, the oldest first.
    pub notes: Vec<Note>,
}

impl Typed for Notes {
    const NAME: &str = "Notes";
    const SCHEMA: &str = r##"{"type": "object", "properties": {"notes": {"type": "array", "items": {"$ref": "#/$defs/Note"}}}, "required": ["notes"]}"##;

    fn uses(types: &mut Types) {
        types.add::<Note>();
    }
}

/// What a client sends to add a note.
#[derive(Deserialize)]
pub struct NewNote {
    /// What the note says, which is not empty.
    pub text: String,
}

impl Typed for NewNote {
    const NAME: &str = "NewNote";
    const SCHEMA: &str = r#"{"type": "object", "properties": {"text": {"type": "string", "minLength": 1}}, "required": ["text"]}"#;
}

/// Lets past a request that names a version of the API alone: the
/// middleware of the group of routes under `/notes`.
fn versioned(request: &mut Parts) -> Result<(), Answered> {
    if request.headers.contains_key("x-api-version") {
        Ok(())
    } else {
        Err(StatusCode::BAD_REQUEST.answer())
    }
}

async fn health() -> &'static str {
    "ok"
}

/// The note a pair of the store holds: its number from its key, and its
/// text from its value. A pair that is not one is no note this application
/// wrote.
fn note(pair: Pair) -> Option<Note> {
    let [_, id] = <[String; 2]>::try_from(pair.key).ok()?;
    let id = id.parse().ok()?;
    let text = String::from_utf8(pair.value).ok()?;
    Some(Note { id, text })
}

/// Every note, read from the store into a [`Note`] each, the oldest
/// first: a store lists its keys in an order of its own.
async fn list(Part(notes): Part<Store>) -> Result<Json<Notes>, StatusCode> {
    let pairs = notes.list(&[NOTES.to_owned()]).await.map_err(|_| FAILED)?;
    let read: Option<Vec<Note>> = pairs.into_iter().map(note).collect();
    let mut notes = read.ok_or(FAILED)?;
    notes.sort_by_key(|note| note.id);
    Ok(Json(Notes { notes }))
}

/// The number a count holds, which this application wrote as text.
fn counted(value: &[u8]) -> Result<u64, StatusCode> {
    let text = std::str::from_utf8(value).ok();
    let number = text.and_then(|text| text.parse().ok());
    number.ok_or(FAILED)
}

/// The number of the next note, one past the last the store counted. Of
/// two notes that ask at once, the store gives it to one, and the other
/// asks again.
async fn numbered(notes: &Store) -> Result<u64, StatusCode> {
    let count = [COUNT.to_owned()];
    for _ in 0..TRIES {
        let read = notes.get(&count).await.map_err(|_| FAILED)?;
        let (last, expected) = match read {
            Some(stamped) => (counted(&stamped.value)?, Some(stamped.versionstamp)),
            None => (0, None),
        };
        let next = last.checked_add(1).ok_or(FAILED)?;
        let written = notes.set_if(&count, next.to_string().into_bytes(), expected);
        if written.await.map_err(|_| FAILED)?.is_some() {
            return Ok(next);
        }
    }
    Err(StatusCode::SERVICE_UNAVAILABLE)
}

/// Keeps the note a client sent, under the next number, once its body
/// held to [`NewNote`]'s schema: one that does not is answered `422` and
/// reaches no store.
async fn add(
    Part(notes): Part<Store>,
    Valid(new): Valid<NewNote>,
) -> Result<(StatusCode, Json<Note>), StatusCode> {
    let id = numbered(&notes).await?;
    let key = [NOTES.to_owned(), id.to_string()];
    let kept = notes.set_if(&key, new.text.as_bytes().to_vec(), None);
    // A number is given once, so nothing is kept under it yet.
    if kept.await.map_err(|_| FAILED)?.is_none() {
        return Err(StatusCode::CONFLICT);
    }
    let note = Note { id, text: new.text };
    Ok((StatusCode::CREATED, Json(note)))
}

/// The application over `notes`, the store its host gives it: its routes,
/// and the contract of those a client calls.
///
/// # Errors
///
/// Where a route cannot be added, or a route's description is not one a
/// contract takes.
pub fn app(notes: impl Kv + Send + 'static) -> Result<App<Context>, Box<dyn Error>> {
    let context = Context {
        notes: Arc::new(notes),
    };
    let group = Group::new("/notes").before(before_fn(versioned));
    let app = App::new(context)
        .get("/health", health)?
        .group(group, |notes| notes.get("", list)?.post("", add))?
        .describe(Operation::get("list notes", "/notes").answers::<Notes>(200))?
        .describe(
            Operation::post("add note", "/notes")
                .body::<NewNote>()
                .checked()
                .answers::<Note>(201),
        )?;
    Ok(app)
}

/// The contract of `app` as an `OpenAPI` document: what `openapi.json`
/// holds once it is released.
#[must_use]
pub fn openapi(app: &App<Context>) -> Option<String> {
    app.contract()
        .map(|contract| contract.openapi(NAME, env!("CARGO_PKG_VERSION")))
}
