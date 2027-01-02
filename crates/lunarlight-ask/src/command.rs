//! The command: one call read, asked and written.

mod call;
mod credential;
mod explain;
mod forge;
mod image;
mod package;
mod reach;
mod version;

use std::io::{self, Read, Write};

use lunarlight_ci::inert_json_within;
use lunarlight_egress::Policy;
use lunarlight_http::Http;
use lunarlight_json::{Limits, Options};
use lunarlight_problem::{Explain, Problem};
use lunarlight_secret::{Secret, Secrets};
use serde_json::Value;
use tokio::runtime::{Builder, Runtime};

use call::{Ask, Call, OfService};

pub use call::USAGE;
pub use explain::CODES;

use crate::messages;

/// The code of a run that wrote an answer.
pub const ANSWERED: u8 = 0;

/// One run of the command: `arguments` after the program's name, its
/// credential in `secrets` or on `input`, over a client of this machine.
/// The answer goes to `out`, and the problem where there is none to `err`.
/// It answers the code the process exits with.
pub fn run(
    arguments: &[String],
    secrets: &impl Secrets,
    input: &mut impl Read,
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    run_over(
        arguments,
        secrets,
        input,
        out,
        err,
        lunarlight_egress_reqwest::client,
    )
}

/// [`run`], over the client `client` makes of the policy the question's
/// requests are held to: the one place a run reaches the network, so a
/// caller with a client of its own hands that over. The client is the one
/// that keeps the policy.
pub fn run_over<H: Http, E: Explain>(
    arguments: &[String],
    secrets: &impl Secrets,
    input: &mut impl Read,
    out: &mut impl Write,
    err: &mut impl Write,
    client: impl FnOnce(Policy) -> Result<H, E>,
) -> u8 {
    let written = if Call::asks_help(arguments) {
        write(out, USAGE)
    } else {
        Call::read(arguments)
            .and_then(|call| answer(&call, secrets, input, client))
            .and_then(|answer| write(out, &line(&answer.to_string())))
    };
    match written {
        Ok(()) => ANSWERED,
        Err(problem) => {
            let problem = explain::saying(problem);
            // Where even this cannot be written, the code still says it.
            let _ = err.write_all(line(&problem.document()).as_bytes());
            problem.exit()
        }
    }
}

/// The JSON `document` on one line, every character that a terminal, a CI's
/// log or a reader of lines acts on written as its escape: a service's own
/// words are in it, and JSON lets a string hold most of them as they are.
fn line(document: &str) -> String {
    let limits = Limits::new().bytes(document.len());
    // What was just written as JSON is read as JSON; were it not, an empty
    // line is no document, and refused by whatever reads one.
    let inert = inert_json_within(document, &Options::new().limits(limits));
    format!("{}\n", inert.unwrap_or_default())
}

/// `text`, written whole.
fn write(out: &mut impl Write, text: &str) -> Result<(), Problem> {
    out.write_all(text.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|why| explain::failed(&messages::explained_failed_written(), &why))
}

/// What `call` is answered, its credential taken out of the answer and of
/// the problem alike.
fn answer<H: Http, E: Explain>(
    call: &Call,
    secrets: &impl Secrets,
    input: &mut impl Read,
    client: impl FnOnce(Policy) -> Result<H, E>,
) -> Result<Value, Problem> {
    let asked = match call.ask() {
        Ask::Version(asked) => return version::answer(call, asked, input),
        Ask::Service(asked) => asked,
    };
    let limit = reach::limit(call)?;
    let policy = reach::policy(call, limit)?;
    let runtime = started(Builder::new_current_thread().enable_all().build())?;
    let answered = runtime.block_on(async {
        let secret = credential::read(call, secrets, input).await?;
        let secret = secret.as_ref();
        let http = reach::client(client(policy))?;
        let answered = reach::within(limit, Box::pin(ask(call, asked, secret, &http))).await;
        answered
            .map(|answer| credential::without(answer, secret))
            .map_err(|problem| credential::kept_out(problem, secret))
    });
    // A lookup that outlived the question is not waited for.
    runtime.shutdown_background();
    answered
}

/// What `built` is, which a request is sent on, or that none can be sent.
fn started(built: io::Result<Runtime>) -> Result<Runtime, Problem> {
    built.map_err(|why| explain::failed(&messages::explained_failed_client(), &why))
}

/// What the service `call` asks answers.
async fn ask<H: Http>(
    call: &Call,
    asked: OfService,
    secret: Option<&Secret<String>>,
    http: &H,
) -> Result<Value, Problem> {
    match asked {
        OfService::Image(asked) => image::answer(call, asked, secret, http).await,
        OfService::Package(asked) => package::answer(call, asked, secret, http).await,
        OfService::Forge(asked) => forge::answer(call, asked, secret, http).await,
    }
}

#[cfg(test)]
mod tests;
