//! The `migrate` commands: the migrations an application keeps run, read
//! and repaired from the command line, through the runners of `moth-sql`
//! that run them as it starts, and without its starting.

use clap::builder::PossibleValuesParser;
use clap::{Arg, ArgAction, ArgGroup, ArgMatches, Command, value_parser};
use lunarlight_moth::{Level, host_line};
use lunarlight_moth_sql::{Listed, Migrating};
use lunarlight_port::Boxed;
use lunarlight_redact::Redactor;
use lunarlight_sql::Repair;

use crate::cli::{Fault, told, unoffered};
use crate::outcome::Outcome;

/// The `migrate` command and its own, where the application keeps a list
/// of migrations: `AppSql::migrate` keeps each in it, with its runner.
pub(crate) fn command(migrating: Option<&Migrating>) -> Option<Command> {
    let histories: Vec<String> = migrating
        .map(Migrating::lists)
        .unwrap_or_default()
        .iter()
        .map(|list| list.history().to_owned())
        .collect();
    let several = histories.len() > 1;
    let history = || {
        Arg::new("history")
            .long("history")
            .value_name("HISTORY")
            .value_parser(PossibleValuesParser::new(histories.clone()))
    };
    let run = Command::new("run")
        .about("Runs each migration that has not run, list by list, in the order of their versions")
        .arg(history().help("Runs the list of this history alone"))
        .arg(
            Arg::new("out-of-order")
                .long("out-of-order")
                .action(ArgAction::SetTrue)
                .help("Runs a migration that has not run below one that has, with the others"),
        );
    let status = Command::new("status")
        .about("Says where each migration stands, and runs none")
        .arg(history().help("Says where the list of this history stands alone"));
    let repair = Command::new("repair")
        .about("Repairs a migration that was begun and did not finish, once someone has looked at what it left")
        .arg(
            Arg::new("version")
                .value_name("VERSION")
                .required(true)
                .value_parser(value_parser!(i64))
                .help("The migration's version"),
        )
        .arg(
            Arg::new("undone")
                .long("undone")
                .action(ArgAction::SetTrue)
                .help("What it changed was taken back by hand: it runs again from its start"),
        )
        .arg(
            Arg::new("done")
                .long("done")
                .action(ArgAction::SetTrue)
                .help("What it was to change was finished by hand: it is recorded as done"),
        )
        .group(
            ArgGroup::new("as")
                .args(["undone", "done"])
                .required(true),
        )
        .arg(
            history()
                .required(several)
                .help("The history of the migration's list, which a program of several lists asks for"),
        );
    (!histories.is_empty()).then(|| {
        Command::new("migrate")
            .about("Runs, reads or repairs the application's migrations")
            .subcommand_required(true)
            .arg_required_else_help(true)
            .subcommand(run)
            .subcommand(status)
            .subcommand(repair)
    })
}

/// The `migrate` command `matches` names, run over what `migrating` keeps,
/// each step before the migrations first, its lines of failure passed
/// through `redactor`.
///
/// What it runs is made here, of clones of the application's runners, and
/// owns them: the application is not started, and may be gone before it
/// runs.
pub(crate) fn chosen(
    migrating: Option<&Migrating>,
    mut matches: ArgMatches,
    redactor: Option<Redactor>,
) -> Boxed<'static, Outcome> {
    let Some(migrating) = migrating else {
        return unoffered("migrate");
    };
    let (name, matches) = matches.remove_subcommand().unwrap_or_default();
    let history = matches
        .try_get_one::<String>("history")
        .ok()
        .flatten()
        .cloned();
    let lists: Vec<&Listed> = migrating
        .lists()
        .iter()
        .filter(|list| {
            history
                .as_ref()
                .is_none_or(|history| list.history() == history)
        })
        .collect();
    let work = match name.as_str() {
        "run" => run(&lists, flag(&matches, "out-of-order")),
        "status" => status(&lists),
        "repair" => {
            let version = matches
                .try_get_one::<i64>("version")
                .ok()
                .flatten()
                .copied()
                .unwrap_or_default();
            let repair = if flag(&matches, "done") {
                Repair::Done
            } else {
                Repair::Undone
            };
            match lists.first() {
                Some(list) => repaired(list, version, repair),
                None => return unoffered("migrate repair"),
            }
        }
        _ => return unoffered(format!("migrate {name}").trim_end()),
    };
    let steps: Vec<(String, Boxed<'static, Result<(), Fault>>)> = migrating
        .steps()
        .iter()
        .map(|step| {
            let work: Boxed<'static, Result<(), Fault>> = Box::pin(step.run());
            (step.name().to_owned(), work)
        })
        .collect();
    Box::pin(async move {
        for (name, step) in steps {
            if let Err(fault) = step.await {
                let said = format!("the step `{name}` failed: {}", told(&*fault));
                let line = host_line(redactor.as_ref(), Level::Error, &said);
                return Outcome::failed(Vec::<String>::new(), [line]);
            }
        }
        let (lines, failure) = work.await;
        if failure.is_empty() {
            return Outcome::done(lines);
        }
        let said = failure
            .iter()
            .map(|(level, said)| host_line(redactor.as_ref(), *level, said));
        Outcome::failed(lines, said)
    })
}

/// What a `migrate` command answered, and why it failed where it did: the
/// lines of its failure, each at its level, none where it did what it was
/// asked.
type Said = (Vec<String>, Vec<(Level, String)>);

/// Whether the flag `id` of `matches` was given.
fn flag(matches: &ArgMatches, id: &str) -> bool {
    matches
        .try_get_one::<bool>(id)
        .ok()
        .flatten()
        .copied()
        .unwrap_or_default()
}

/// Runs each of `lists` in turn, and stops at the first that fails: what
/// ran of each, and why the run failed where one did, after the migrations
/// it ran of that list before it stopped, which are kept.
fn run(lists: &[&Listed], out_of_order: bool) -> Boxed<'static, Said> {
    let runs: Vec<_> = lists
        .iter()
        .map(|list| (list.history().to_owned(), list.run(out_of_order)))
        .collect();
    Box::pin(async move {
        let mut lines = Vec::new();
        for (history, run) in runs {
            match run.await {
                Ok(migrated) => {
                    if migrated.lapses > 0 {
                        lines.push(format!(
                            "{history}: took the lease after {} runners in a row let it lapse",
                            migrated.lapses
                        ));
                    }
                    if migrated.ran.is_empty() {
                        lines.push(format!("{history}: none to run"));
                    }
                    for applied in migrated.ran {
                        lines.push(format!(
                            "{history}: ran {} {}",
                            applied.version, applied.name
                        ));
                    }
                }
                Err(error) => {
                    let mut failure: Vec<(Level, String)> = error
                        .ran()
                        .iter()
                        .map(|applied| {
                            let said = format!(
                                "{history}: ran {} {} before it stopped",
                                applied.version, applied.name
                            );
                            (Level::Info, said)
                        })
                        .collect();
                    failure.push((Level::Error, format!("{history}: {}", told(&error))));
                    return (lines, failure);
                }
            }
        }
        (lines, Vec::new())
    })
}

/// Where each migration of each of `lists` stands, a line each: its
/// history, its version, where it stands, its name, and when it ran where
/// it did.
fn status(lists: &[&Listed]) -> Boxed<'static, Said> {
    let statuses: Vec<_> = lists
        .iter()
        .map(|list| (list.history().to_owned(), list.status()))
        .collect();
    Box::pin(async move {
        let mut lines = Vec::new();
        for (history, status) in statuses {
            match status.await {
                Ok(entries) => lines.extend(entries.into_iter().map(|entry| {
                    let said = format!(
                        "{history} {} {} {}",
                        entry.version,
                        entry.state.name(),
                        entry.name
                    );
                    match entry.ran_at {
                        Some(ran_at) => format!("{said} {ran_at}"),
                        None => said,
                    }
                })),
                Err(error) => {
                    let said = format!("{history}: {}", told(&error));
                    return (lines, vec![(Level::Error, said)]);
                }
            }
        }
        (lines, Vec::new())
    })
}

/// Repairs the migration `version` of `list` as `repair` says. A
/// migration the record holds as begun is what an operator names, so one
/// it does not is a command that failed, which changed nothing.
fn repaired(list: &Listed, version: i64, repair: Repair) -> Boxed<'static, Said> {
    let history = list.history().to_owned();
    let how = match repair {
        Repair::Done => "done",
        Repair::Undone => "undone",
    };
    let repairing = list.repair(version, repair);
    Box::pin(async move {
        let said = match repairing.await {
            Ok(true) => {
                return (
                    vec![format!("{history}: migration {version} repaired as {how}")],
                    Vec::new(),
                );
            }
            Ok(false) => format!(
                "{history}: no migration {version} was begun and left unfinished; nothing changed"
            ),
            Err(error) => format!("{history}: {}", told(&error)),
        };
        (Vec::new(), vec![(Level::Error, said)])
    })
}

#[cfg(test)]
mod tests;
