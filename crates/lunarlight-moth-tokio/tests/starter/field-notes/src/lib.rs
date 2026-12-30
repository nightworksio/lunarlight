//! Notes kept in a database and served as JSON: the application, which
//! `main` hands to its host and the tests run with no server.

use std::error::Error;
use std::time::Duration;

use http::StatusCode;
use http::request::Parts;
use lunarlight_clock::SystemClock;
use lunarlight_contract::Operation;
use lunarlight_moth::{Answer, Answered, App, Group, Holds, Json, Part, before_fn};
use lunarlight_moth_contract::{AppContract, Typed, Types, Valid};
use lunarlight_moth_sql::AppSql;
use lunarlight_moth_tokio::{Store, TokioTimer};
use lunarlight_sql::{Columns, Database, Migrations, Migrator, Named, SqlError};
use lunarlight_store::{Leases, SqlKv};
use serde::{Deserialize, Serialize};

/// What the migrations' history is kept under, and the contract's title.
const NAME: &str = "field-notes";

/// What this copy of the program holds the migrations' lease as: each copy
/// that runs beside it is given a name of its own.
const HOLDER: &str = "field-notes-1";

/// Every note, the oldest first.
const LIST: &str = "SELECT id, text FROM notes ORDER BY id";

/// Keeps a note, and answers the row it is kept as.
const ADD: &str = "INSERT INTO notes (text) VALUES ($1) RETURNING id, text";

/// How long one copy of the program holds the lease its migrations run
/// under before another may take it.
const LEASE: Duration = Duration::from_secs(300);

/// The database every handler asks, over the one the host opened.
pub type Db = Database<Store>;

/// What the handlers use: the database.
pub struct Context {
    database: Db,
}

impl Holds<Db> for Context {
    fn part(&self) -> Db {
        self.database.clone()
    }
}

/// A note, as its row holds it and as a client reads it.
#[derive(Serialize)]
pub struct Note {
    /// The number the database gave it.
    pub id: i64,
    /// What it says.
    pub text: String,
}

impl Named for Note {
    fn named(columns: &mut Columns<'_>) -> Result<Self, SqlError> {
        Ok(Self {
            id: columns.get("id")?,
            text: columns.get("text")?,
        })
    }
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

/// Every note, read from the database into a [`Note`] each.
async fn list(Part(database): Part<Db>) -> Result<Json<Notes>, StatusCode> {
    let notes = database
        .rows_named(LIST, ())
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(Notes { notes }))
}

/// Keeps the note a client sent, once its body held to [`NewNote`]'s
/// schema: one that does not is answered `422` and reaches no statement.
async fn add(
    Part(database): Part<Db>,
    Valid(new): Valid<NewNote>,
) -> Result<(StatusCode, Json<Note>), StatusCode> {
    let note = database
        .one_named(ADD, (new.text,))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok((StatusCode::CREATED, Json(note)))
}

/// The application over `store`: its migrations, which run as it starts,
/// its routes, and the contract of those a client calls.
///
/// # Errors
///
/// Where a migration's file is not named for its version, a route cannot
/// be added, or a route's description is not one a contract takes.
pub fn app(store: Store) -> Result<App<Context>, Box<dyn Error>> {
    let migrations = Migrations::from_files(
        NAME,
        [(
            "0001_notes.sql",
            include_str!("../migrations/0001_notes.sql"),
        )],
    )?;
    let kv = SqlKv::new(store.clone(), "leases");
    let leases = Leases::new(
        kv.clone(),
        SystemClock,
        vec!["migrations".to_owned()],
        LEASE,
    )?;
    let migrator = Migrator::new(store.clone(), leases, TokioTimer, HOLDER);
    let context = Context {
        database: Database::new(store),
    };
    let group = Group::new("/notes").before(before_fn(versioned));
    let app = App::new(context)
        .before_migrations("leases", move || {
            let kv = kv.clone();
            async move { kv.lay_out().await }
        })
        .migrate(migrator, migrations)?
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
