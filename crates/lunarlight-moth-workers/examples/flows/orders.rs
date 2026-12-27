//! The example's workflow, whose steps Cloudflare's Workflows record.

use std::sync::Arc;
use std::time::Duration;

use lunarlight_moth_workers::d1::D1;
use lunarlight_store::{Sql as _, Statement, Value};
use lunarlight_workflow::{
    Attempt, Doubled, Failure, Flow, Steps, Stop, Tries, Workflow, Workflows,
};

/// The bytes of the value of the charge of a `huge` order: past the
/// MiB the platform records of a step's value.
const HUGE: usize = 3 << 20;

/// The workflow of an order of `word`: its charge, which is busy at its
/// first try and done at its second, refused for good where the word
/// is `never`, or answers more than the platform records of a step
/// where it is `huge`; three seconds' cool-off; and its word written
/// down with the try its charge took and the key of its shipping's try.
pub(crate) fn orders(flow: Flow<String>, db: Arc<D1>) -> Result<Workflows, Doubled> {
    let body = move |steps: Steps, word: String| {
        let db = Arc::clone(&db);
        async move {
            let (refused, huge) = (word == "never", word == "huge");
            let charge = move |attempt: Attempt| async move {
                match attempt.number() {
                    _ if refused => Err(Failure::never("the card was refused")),
                    _ if huge => Ok("x".repeat(HUGE)),
                    1 => Err(Failure::after("busy", Duration::from_secs(1))),
                    took => Ok(took.to_string()),
                }
            };
            let took: String = steps.run("charge", Tries::STANDARD, charge).await?;
            steps.sleep("cool off", Duration::from_secs(3)).await?;
            let ship = move |attempt: Attempt| {
                let db = Arc::clone(&db);
                let said = format!("{word}:{took}:{}", attempt.key());
                async move {
                    let insert = "INSERT INTO flowed (said) VALUES (?1)";
                    let statement = Statement::change(insert, vec![Value::Text(said)]);
                    db.transaction(vec![statement])
                        .await
                        .map(|_| String::new())
                        .map_err(Failure::again)
                }
            };
            let _shipped: String = steps.run("ship", Tries::STANDARD, ship).await?;
            Ok::<(), Stop>(())
        }
    };
    Workflows::new().with(Workflow::new(flow, body))
}
