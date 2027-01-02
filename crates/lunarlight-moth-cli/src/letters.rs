//! The `letters` commands: the messages an application keeps set aside read,
//! sent again and let go of from the command line, in the tables
//! `moth-queue` keeps, and without the application's starting.

use std::error::Error;
use std::future::ready;

use clap::builder::PossibleValuesParser;
use clap::{Arg, ArgAction, ArgMatches, Command, value_parser};
use lunarlight_log::Level;
use lunarlight_moth::host_line;
use lunarlight_port::Boxed;
use lunarlight_queue::{DeadLetter, Letters, MessageId, QueueName, Shelf};
use lunarlight_redact::Redactor;

use crate::cli::{flag, told, unoffered};
use crate::outcome::Outcome;

/// How many messages of a queue `letters list` reads where it is told no
/// other number.
const MOST: &str = "20";

/// The `letters` command and its own, where the application says where its
/// messages set aside are kept: `AppQueues::keep_letters` keeps it.
pub(crate) fn command(letters: Option<&Letters>) -> Option<Command> {
    let shelves = letters.map(Letters::shelves).unwrap_or_default();
    let names: Vec<&'static str> = shelves.iter().map(Shelf::name).collect();
    let mut queues: Vec<String> = shelves
        .iter()
        .flat_map(Shelf::queues)
        .map(|queue| queue.as_str().to_owned())
        .collect();
    queues.sort_unstable();
    queues.dedup();
    let several = names.len() > 1;
    let shelf = || {
        Arg::new("shelf")
            .long("in")
            .value_name("WHERE")
            .value_parser(PossibleValuesParser::new(names.clone()))
            .help("Where the messages are kept: `queue`, the queues' table, or `outbox`, what a queue refused")
    };
    let queue = || {
        Arg::new("queue")
            .value_name("QUEUE")
            .value_parser(PossibleValuesParser::new(queues.clone()))
            .help("The queue the message was for")
    };
    let id = || {
        Arg::new("id")
            .value_name("ID")
            .value_parser(MessageId::new)
            .help("The message's id")
    };
    let list = Command::new("list")
        .about("Lists the messages set aside, each with why, the first set aside first")
        .arg(queue().long("queue").help("Lists this queue's alone"))
        .arg(shelf())
        .arg(
            Arg::new("most")
                .long("most")
                .value_name("NUMBER")
                .value_parser(value_parser!(u32).range(1..=1000))
                .default_value(MOST)
                .help("The most messages of each queue that are read"),
        )
        .arg(
            Arg::new("text")
                .long("text")
                .action(ArgAction::SetTrue)
                .help("Shows what each message says as well, every credential in it withheld"),
        );
    let again = Command::new("again")
        .about("Has a message set aside tried again from its first try, or every one of a queue")
        .arg(queue().required(true))
        .arg(id().required_unless_present("all"))
        .arg(
            Arg::new("all")
                .long("all")
                .action(ArgAction::SetTrue)
                .conflicts_with("id")
                .help("Every message of the queue that is set aside"),
        )
        .arg(shelf().required(several));
    let forget = Command::new("forget")
        .about("Lets go of a message set aside for good, its work undone")
        .arg(queue().required(true))
        .arg(id().required(true))
        .arg(
            Arg::new("yes")
                .long("yes")
                .action(ArgAction::SetTrue)
                .help("Lets go of it; without this, nothing is changed"),
        )
        .arg(shelf().required(several));
    (!queues.is_empty()).then(|| {
        Command::new("letters")
            .about("Reads the messages set aside, sends them again or lets one go")
            .subcommand_required(true)
            .arg_required_else_help(true)
            .subcommand(list)
            .subcommand(again)
            .subcommand(forget)
    })
}

/// What a `letters` command answers, or why it failed.
type Said = Result<Vec<String>, String>;

/// The `letters` command `matches` names, run over what `letters` keeps,
/// each line it says passed through `redactor`: a reason and a message are
/// what another system said and what a person wrote.
pub(crate) fn chosen(
    letters: Option<&Letters>,
    mut matches: ArgMatches,
    redactor: Option<Redactor>,
) -> Boxed<'static, Outcome> {
    let (name, matches) = matches.remove_subcommand().unwrap_or_default();
    let shelf = text(&matches, "shelf");
    let shelves: Vec<&Shelf> = letters
        .map(Letters::shelves)
        .unwrap_or_default()
        .iter()
        .filter(|kept| shelf.as_ref().is_none_or(|shelf| kept.name() == shelf))
        .collect();
    let queue = text(&matches, "queue");
    let id = matches.try_get_one::<MessageId>("id").ok().flatten();
    let kept = queue.as_ref().and_then(|queue| kept(&shelves, queue));
    if let Ok(Some(&most)) = matches.try_get_one::<u32>("most") {
        let shelves = shelves.into_iter().cloned().collect();
        let listed = list(shelves, queue, most, flag(&matches, "text"));
        return outcome(Box::pin(listed), redactor);
    }
    let work: Boxed<'static, Said> = match (name.as_str(), kept, id) {
        ("again", Some((shelf, queue)), Some(id)) => {
            one(shelf.revive(queue, id), queue, id, "is tried again")
        }
        ("again", Some((shelf, queue)), None) => all(shelf.revive_all(queue), queue),
        ("forget", Some((shelf, queue)), Some(id)) if flag(&matches, "yes") => {
            one(shelf.discard(queue, id), queue, id, "is let go of")
        }
        ("forget", Some((_, queue)), Some(id)) => Box::pin(ready(Err(format!(
            "{queue} {id} would be let go of for good, its work undone; say so with --yes"
        )))),
        ("again" | "forget", None, _) => Box::pin(ready(Err(
            "no message of that queue is kept there".to_owned(),
        ))),
        _ => return unoffered(format!("letters {name}").trim_end()),
    };
    outcome(work, redactor)
}

/// What the program answers once `work` is done, each line it says passed
/// through `redactor`.
fn outcome(work: Boxed<'static, Said>, redactor: Option<Redactor>) -> Boxed<'static, Outcome> {
    Box::pin(async move {
        match work.await {
            Ok(lines) => Outcome::done(lines.iter().map(|line| shown(redactor.as_ref(), line))),
            Err(said) => {
                let line = host_line(redactor.as_ref(), Level::Error, &said);
                Outcome::failed(Vec::<String>::new(), [line])
            }
        }
    })
}

/// The first of `shelves` that keeps messages of the queue `named`, and the
/// queue.
fn kept<'a>(shelves: &[&'a Shelf], named: &str) -> Option<(&'a Shelf, &'a QueueName)> {
    shelves.iter().find_map(|shelf| {
        let queue = shelf.queues().iter().find(|kept| kept.as_str() == named)?;
        Some((*shelf, queue))
    })
}

/// The text the argument `id` of `matches` was given.
fn text(matches: &ArgMatches, id: &str) -> Option<String> {
    matches.try_get_one::<String>(id).ok().flatten().cloned()
}

/// `line` through `redactor`, or that it is withheld where there is none.
fn shown(redactor: Option<&Redactor>, line: &str) -> String {
    redactor.map_or_else(
        || "a line is withheld, as no redactor could be built".to_owned(),
        |redactor| redactor.text(line).into_owned(),
    )
}

/// What `changing` the message `id` of `queue` came to: that it `is` what
/// was asked, or that it is not set aside, which changed nothing.
fn one<E: Error + Send + 'static>(
    changing: Boxed<'static, Result<bool, E>>,
    queue: &QueueName,
    id: &MessageId,
    is: &'static str,
) -> Boxed<'static, Said> {
    let named = format!("{queue} {id}");
    Box::pin(async move {
        match changing.await {
            Ok(true) => Ok(vec![format!("{named} {is}")]),
            Ok(false) => Err(format!("{named} is not set aside; nothing changed")),
            Err(error) => Err(told(&error)),
        }
    })
}

/// How many messages of `queue` the work `reviving` had tried again.
fn all<E: Error + Send + 'static>(
    reviving: Boxed<'static, Result<u64, E>>,
    queue: &QueueName,
) -> Boxed<'static, Said> {
    let queue = queue.clone();
    Box::pin(async move {
        let count = reviving.await.map_err(|error| told(&error))?;
        Ok(vec![format!("{queue}: messages tried again: {count}")])
    })
}

/// The messages each of `shelves` keeps of each of its queues, or of
/// `queue` alone, at most `most` of each queue: a line for each, and one of
/// its text where `text` asks for it.
async fn list(shelves: Vec<Shelf>, queue: Option<String>, most: u32, text: bool) -> Said {
    let mut lines = Vec::new();
    for shelf in shelves {
        let asked = shelf
            .queues()
            .iter()
            .filter(|kept| queue.as_ref().is_none_or(|queue| kept.as_str() == queue));
        for queue in asked {
            let letters = shelf
                .read(queue, most)
                .await
                .map_err(|error| told(&error))?;
            let whole = u32::try_from(letters.len()).is_ok_and(|read| read == most);
            for letter in &letters {
                lines.push(line(shelf.name(), letter));
                let said = letter.body().filter(|_| text);
                lines.extend(said.map(|body| format!("  {}", on_one_line(body))));
            }
            if whole {
                lines.push(format!(
                    "{} {queue}: the first {most}; more may be set aside",
                    shelf.name()
                ));
            }
        }
    }
    if lines.is_empty() {
        lines.push("no message is set aside".to_owned());
    }
    Ok(lines)
}

/// The line that says which message `letter` is, on the shelf `shelf`, and
/// why it was set aside: never what it says.
fn line(shelf: &str, letter: &DeadLetter) -> String {
    format!(
        "{shelf} {} {} {} at try {}: {}",
        letter.queue(),
        letter.id(),
        letter.aside().kind().name(),
        letter.attempts(),
        on_one_line(letter.aside().reason())
    )
}

/// `text` with each control character a space, so that what another system
/// said writes no line of its own and moves no terminal's cursor.
fn on_one_line(text: &str) -> String {
    text.replace(char::is_control, " ")
}

#[cfg(test)]
mod tests;
