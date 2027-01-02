//! The example's workflow, whose steps Cloudflare's Workflows record.

use std::sync::Arc;
use std::time::Duration;

use lunarlight_moth_workers::d1::D1Sql;
use lunarlight_port::{Boxed, Raced, first};
use lunarlight_store::{Sql as _, Statement, Value};
use lunarlight_workflow::{
    Attempt, DoubledWorkflow, Flow, STANDARD_TRIES, Steps, StopError, WorkError, Workflow,
    Workflows,
};

/// The bytes of the value of the charge of a `huge` order: past the
/// MiB the platform records of a step's value.
const HUGE: usize = 3 << 20;

/// The workflow of an order of `word`: its charge, which is busy at its
/// first try and done at its second, refused for good where the word
/// is `never` or `beside`, or answers more than the platform records of a
/// step where it is `huge`; three seconds' cool-off; and its word written
/// down with the try its charge took and the key of its shipping's try.
///
/// An order whose charge failed is refunded, busy at its first try as well, and
/// then fails for its charge. The charge of `beside` is asked for beside a sleep
/// of a day, which its failure gives up. The body of `hushed`, whose charge is as
/// long as a `huge` one's, ends as though nothing had stopped it.
pub(crate) fn orders(flow: Flow<String>, db: Arc<D1Sql>) -> Result<Workflows, DoubledWorkflow> {
    let body = move |steps: Steps, word: String| {
        let db = Arc::clone(&db);
        async move {
            let took = match charged(&steps, &word).await {
                Ok(took) => took,
                Err(_) if word == "hushed" => return Ok(()),
                Err(stop) => {
                    let refund = busy_once(&db, "refunded".to_owned());
                    let refund = steps.run::<String, _, _>("refund", STANDARD_TRIES, refund);
                    refund.await.ok();
                    return Err(stop);
                }
            };
            steps.sleep("cool off", Duration::from_secs(3)).await?;
            let ship =
                move |attempt: Attempt| written(&db, format!("{word}:{took}:{}", attempt.key()));
            let _shipped: String = steps.run("ship", STANDARD_TRIES, ship).await?;
            Ok::<(), StopError>(())
        }
    };
    Workflows::new().with(Workflow::new(flow, body))
}

/// The try the charge of an order of `word` took.
async fn charged(steps: &Steps, word: &str) -> Result<String, StopError> {
    let beside = word == "beside";
    let (refused, huge) = (
        beside || word == "never",
        word == "huge" || word == "hushed",
    );
    let charge = move |attempt: Attempt| async move {
        match attempt.number() {
            _ if refused => Err(WorkError::never("the card was refused")),
            _ if huge => Ok("x".repeat(HUGE)),
            1 => Err(WorkError::after("busy", Duration::from_secs(1))),
            took => Ok(took.to_string()),
        }
    };
    let charging = steps.run("charge", STANDARD_TRIES, charge);
    if !beside {
        return charging.await;
    }
    let day = steps.sleep("a day", Duration::from_hours(24));
    match first(day, charging).await {
        Raced::One(slept) => slept.map(|()| String::new()),
        Raced::Other(charged) => charged,
    }
}

/// The work of a step that writes `said` down with its try's number and key, and
/// is busy at its first try.
fn busy_once(
    db: &Arc<D1Sql>,
    said: String,
) -> impl Fn(Attempt) -> Boxed<'static, Result<String, WorkError>> + Send + Sync + use<> {
    let db = Arc::clone(db);
    move |attempt: Attempt| {
        if attempt.number() == 1 {
            let busy = WorkError::after("busy", Duration::from_secs(1));
            return Box::pin(async move { Err(busy) });
        }
        let said = format!("{said}:{}:{}", attempt.number(), attempt.key());
        Box::pin(written(&db, said))
    }
}

/// Writes `said` down, and answers nothing of note.
fn written(
    db: &Arc<D1Sql>,
    said: String,
) -> impl Future<Output = Result<String, WorkError>> + Send + use<> {
    let db = Arc::clone(db);
    async move {
        let insert = "INSERT INTO flowed (said) VALUES (?1)";
        let statement = Statement::change(insert, vec![Value::Text(said)]);
        db.transaction(vec![statement])
            .await
            .map(|_| String::new())
            .map_err(WorkError::again)
    }
}
