//! What the example's Durable Objects do beside the connections they hold: a
//! tally each, which a Worker's typed calls add to and read, and whose alarm
//! adds ten, at its second try.

use std::error::Error;
use std::time::Duration;

use http::StatusCode;
use lunarlight_json::{New, Node};
use lunarlight_moth::{App, Hold, Param, Parameter};
use lunarlight_moth_workers::{Alarm, CallError, Calls, Env, Object, Woken, Worker, Working};
use lunarlight_queue::{Message, Unfit, WorkError};
use lunarlight_store::{Answer, Sql as _, Statement, Value};

/// What a tally is asked.
enum Ask {
    /// To add one.
    Add,
    /// What it stands at.
    Read,
    /// To set its alarm so many milliseconds from now.
    Wake(u64),
    /// To clear its alarm.
    Clear,
    /// To fail, naming a wait.
    Fail,
}

impl Ask {
    /// The ask a path names.
    fn named(name: &str) -> Option<Self> {
        match name {
            "add" => Some(Self::Add),
            "read" => Some(Self::Read),
            "soon" => Some(Self::Wake(100)),
            "later" => Some(Self::Wake(3_600_000)),
            "clear" => Some(Self::Clear),
            "fail" => Some(Self::Fail),
            _ => None,
        }
    }
}

impl Message for Ask {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        match self {
            Self::Add => write(&New::String("add")),
            Self::Read => write(&New::String("read")),
            Self::Clear => write(&New::String("clear")),
            Self::Fail => write(&New::String("fail")),
            Self::Wake(after) => write(&New::from(*after)),
        }
    }

    fn read(node: Node<'_>) -> Result<Self, Unfit> {
        let named = node.as_str().and_then(Self::named);
        named
            .or_else(|| node.as_u64().map(Self::Wake))
            .ok_or_else(|| Unfit::new("it asks nothing of a tally"))
    }
}

/// What a tally answers: what it stands at, and whether its alarm is set.
struct Told(String);

impl Message for Told {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        write(&New::String(&self.0))
    }

    fn read(node: Node<'_>) -> Result<Self, Unfit> {
        let told = node
            .as_str()
            .ok_or_else(|| Unfit::new("it tells nothing of a tally"))?;
        Ok(Self(told.to_owned()))
    }
}

/// The tallies: one for each object, in its own database.
struct Tallies;

/// Adds `more` to the tally of `object`, and answers what it stands at.
async fn added(object: &Object, more: i64) -> Result<i64, WorkError> {
    let sql = object.sql();
    let sql = sql.ok_or_else(|| WorkError::again("the object has no storage"))?;
    let statements = vec![
        Statement::change(
            "CREATE TABLE IF NOT EXISTS tally (one INTEGER PRIMARY KEY, count INTEGER NOT NULL)",
            Vec::new(),
        ),
        Statement::change(
            "INSERT INTO tally (one, count) VALUES (1, ?1) ON CONFLICT (one) DO UPDATE SET count = count + ?1",
            vec![more.into()],
        ),
        Statement::query("SELECT count FROM tally", Vec::new()),
    ];
    let answers = sql
        .transaction(statements)
        .await
        .map_err(WorkError::again)?;
    let last = answers.into_iter().next_back();
    let rows = last.map_or_else(Vec::new, |answer: Answer| answer.rows);
    match rows.first().map(Vec::as_slice) {
        Some([Value::Integer(count)]) => Ok(*count),
        _ => Err(WorkError::never("the tally holds no count")),
    }
}

impl Calls for Tallies {
    type Call = Ask;
    type Reply = Told;

    fn called<'a>(&'a self, object: &'a Object, call: Ask) -> Working<'a, Told> {
        Box::pin(async move {
            let more = match call {
                Ask::Add => 1,
                Ask::Read => 0,
                Ask::Wake(after) => {
                    let after = Duration::from_millis(after);
                    object.wake_after(after).await.map_err(WorkError::again)?;
                    0
                }
                Ask::Clear => {
                    object.wake_never().await.map_err(WorkError::again)?;
                    0
                }
                Ask::Fail => return Err(WorkError::after("busy", Duration::from_millis(1_500))),
            };
            let count = added(object, more).await?;
            let set = object.wakes_at().await.map_err(WorkError::again)?.is_some();
            Ok(Told(format!("{count} {set}")))
        })
    }
}

impl Alarm for Tallies {
    /// The first try fails, so that the platform fires it again.
    fn woken<'a>(&'a self, object: &'a Object, woken: Woken) -> Working<'a> {
        Box::pin(async move {
            if woken.retries() == 0 {
                return Err(WorkError::again("the first try of an alarm"));
            }
            added(object, 10).await.map(drop)
        })
    }
}

/// `worker`, whose objects are tallies.
pub fn answering<C: Send + Sync + 'static, K: Hold>(worker: Worker<C, K>) -> Worker<C, K> {
    worker.calls(Tallies).alarm(Tallies)
}

/// The tally a path names.
struct Name;

impl Parameter for Name {
    const NAME: &str = "name";
    type Value = String;
}

/// What a path asks of it.
struct Asked;

impl Parameter for Asked {
    const NAME: &str = "ask";
    type Value = String;
}

/// `app`, whose route asks a tally what its path says and answers what it was
/// told, or the kind of the error and its words, and another how the tallies
/// show themselves.
pub fn routed<C: Send + Sync + 'static>(app: App<C>, env: &Env) -> Result<App<C>, Box<dyn Error>> {
    let tallies = env.calls::<Tallies>("HELD")?;
    let shown = format!("{tallies:?}");
    let show = move || std::future::ready(shown.clone());
    let ask = move |Param(name): Param<Name>, Param(asked): Param<Asked>| {
        let tallies = tallies.clone();
        async move {
            let call = Ask::named(&asked).ok_or(StatusCode::NOT_FOUND)?;
            let told = tallies.call(&format!("tally-{name}"), &call).await;
            Ok::<_, StatusCode>(match told {
                Ok(Told(told)) => told,
                Err(CallError::Failed(failure)) => {
                    format!("{} {:?}", failure.kind(), failure.named())
                }
                Err(uncalled) => format!("{} {uncalled}", uncalled.kind()),
            })
        }
    };
    Ok(app
        .post("/tallies/{name}/{ask}", ask)?
        .get("/tallies", show)?)
}
