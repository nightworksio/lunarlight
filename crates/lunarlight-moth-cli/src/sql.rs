//! The `migrate` commands: an application's migrations run, read and
//! repaired from the command line, through the runner of `moth-sql` that
//! runs them as the application starts.

use std::error::Error;
use std::future::Future;

use clap::builder::PossibleValuesParser;
use clap::{Arg, ArgAction, ArgGroup, ArgMatches, Command, value_parser};
use lunarlight_clock::{Clock, Timer};
use lunarlight_moth::{Level, host_line};
use lunarlight_moth_sql::{Entry, Migrated, MigrationError, Migrations, Migrator, Repair, Sql};
use lunarlight_port::Boxed;
use lunarlight_redact::Redactor;
use lunarlight_store::Kv;

use crate::cli::{Fault, told, unoffered};
use crate::error::CommandError;
use crate::outcome::Outcome;

/// A list of migrations and the runner that runs it, its types forgotten.
///
/// Each command runs one list once and the program ends, so each takes the
/// list whole, and the future it answers owns its runner: it borrows
/// nothing, and is `Send` where the runner is, as the start step of
/// `AppSql::migrate` is.
trait List: Send {
    /// The list's history: its name.
    fn history(&self) -> &str;

    /// Runs each migration that has not run, out of order too where
    /// `out_of_order` says so.
    fn run(self: Box<Self>, out_of_order: bool)
    -> Boxed<'static, Result<Migrated, MigrationError>>;

    /// Where each migration stands.
    fn status(self: Box<Self>) -> Boxed<'static, Result<Vec<Entry>, MigrationError>>;

    /// Repairs the migration `version`, which was begun and did not finish,
    /// as `repair` says.
    fn repair(
        self: Box<Self>,
        version: i64,
        repair: Repair,
    ) -> Boxed<'static, Result<bool, MigrationError>>;
}

/// A list and its runner.
struct Listed<S, K, L, T> {
    migrator: Migrator<S, K, L, T>,
    migrations: Migrations,
}

impl<S, K, L, T> List for Listed<S, K, L, T>
where
    S: Sql + Send + 'static,
    K: Kv + Send + 'static,
    L: Clock + Send + 'static,
    T: Timer + Send + 'static,
{
    fn history(&self) -> &str {
        self.migrations.history()
    }

    fn run(
        self: Box<Self>,
        out_of_order: bool,
    ) -> Boxed<'static, Result<Migrated, MigrationError>> {
        let Self {
            migrator,
            migrations,
        } = *self;
        // The runner keeps what the application told it unless the
        // operator asks for more: a flag left off turns nothing off.
        let migrator = if out_of_order {
            migrator.out_of_order(true)
        } else {
            migrator
        };
        Box::pin(async move { migrator.run(&migrations).await })
    }

    fn status(self: Box<Self>) -> Boxed<'static, Result<Vec<Entry>, MigrationError>> {
        let Self {
            migrator,
            migrations,
        } = *self;
        Box::pin(async move { migrator.status(&migrations).await })
    }

    fn repair(
        self: Box<Self>,
        version: i64,
        repair: Repair,
    ) -> Boxed<'static, Result<bool, MigrationError>> {
        let Self {
            migrator,
            migrations,
        } = *self;
        Box::pin(async move { migrator.repair(&migrations, version, repair).await })
    }
}

/// A step each `migrate` command runs first, under its name.
struct Step {
    name: String,
    work: Boxed<'static, Result<(), Fault>>,
}

/// The lists of migrations a program runs, in the order they were given,
/// and the steps that run before any of them is read.
#[derive(Default)]
pub(crate) struct Lists {
    lists: Vec<Box<dyn List>>,
    steps: Vec<Step>,
}

impl Lists {
    /// Adds `migrations`, run through `migrator`.
    ///
    /// # Errors
    ///
    /// [`CommandError::History`] where a list of its history was added
    /// before.
    pub(crate) fn add<S, K, L, T>(
        &mut self,
        migrator: Migrator<S, K, L, T>,
        migrations: Migrations,
    ) -> Result<(), CommandError>
    where
        S: Sql + Send + 'static,
        K: Kv + Send + 'static,
        L: Clock + Send + 'static,
        T: Timer + Send + 'static,
    {
        let history = migrations.history();
        if self.lists.iter().any(|list| list.history() == history) {
            return Err(CommandError::History {
                history: history.to_owned(),
            });
        }
        self.lists.push(Box::new(Listed {
            migrator,
            migrations,
        }));
        Ok(())
    }

    /// Adds `work` as the step `name`, which each `migrate` command runs
    /// first.
    pub(crate) fn prepare<T, E>(
        &mut self,
        name: String,
        work: impl Future<Output = Result<T, E>> + Send + 'static,
    ) where
        E: Error + Send + Sync + 'static,
    {
        let work = async move {
            match work.await {
                Ok(_) => Ok(()),
                Err(fault) => Err(Box::new(fault) as Fault),
            }
        };
        self.steps.push(Step {
            name,
            work: Box::pin(work),
        });
    }

    /// The `migrate` command and its own, where there is a list to run.
    pub(crate) fn command(&self) -> Option<Command> {
        let histories: Vec<String> = self
            .lists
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

    /// The `migrate` command `matches` names, run, its lines of failure
    /// passed through `redactor`.
    pub(crate) fn chosen(
        self,
        mut matches: ArgMatches,
        redactor: Option<Redactor>,
    ) -> Boxed<'static, Outcome> {
        let (name, matches) = matches.remove_subcommand().unwrap_or_default();
        let history = matches
            .try_get_one::<String>("history")
            .ok()
            .flatten()
            .cloned();
        let Self { lists, steps } = self;
        let lists: Vec<Box<dyn List>> = lists
            .into_iter()
            .filter(|list| {
                history
                    .as_ref()
                    .is_none_or(|history| list.history() == history)
            })
            .collect();
        let work = match name.as_str() {
            "run" => run(lists, flag(&matches, "out-of-order")),
            "status" => status(lists),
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
                match lists.into_iter().next() {
                    Some(list) => repaired(list, version, repair),
                    None => return unoffered("migrate repair"),
                }
            }
            _ => return unoffered(format!("migrate {name}").trim_end()),
        };
        Box::pin(async move {
            for step in steps {
                if let Err(fault) = step.work.await {
                    let said = format!("the step `{}` failed: {}", step.name, told(&*fault));
                    let line = host_line(redactor.as_ref(), Level::Error, &said);
                    return Outcome::failed(Vec::<String>::new(), [line]);
                }
            }
            let (lines, failure) = work.await;
            match failure {
                None => Outcome::done(lines),
                Some(said) => {
                    Outcome::failed(lines, [host_line(redactor.as_ref(), Level::Error, &said)])
                }
            }
        })
    }
}

/// What a `migrate` command answered, and why it failed where it did.
type Said = (Vec<String>, Option<String>);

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
/// ran of each, and why the run failed where one did.
fn run(lists: Vec<Box<dyn List>>, out_of_order: bool) -> Boxed<'static, Said> {
    Box::pin(async move {
        let mut lines = Vec::new();
        for list in lists {
            let history = list.history().to_owned();
            match list.run(out_of_order).await {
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
                Err(error) => return (lines, Some(format!("{history}: {}", told(&error)))),
            }
        }
        (lines, None)
    })
}

/// Where each migration of each of `lists` stands, a line each: its
/// history, its version, where it stands, its name, and when it ran where
/// it did.
fn status(lists: Vec<Box<dyn List>>) -> Boxed<'static, Said> {
    Box::pin(async move {
        let mut lines = Vec::new();
        for list in lists {
            let history = list.history().to_owned();
            match list.status().await {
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
                Err(error) => return (lines, Some(format!("{history}: {}", told(&error)))),
            }
        }
        (lines, None)
    })
}

/// Repairs the migration `version` of `list` as `repair` says. A
/// migration the record holds as begun is what an operator names, so one
/// it does not is a command that failed, which changed nothing.
fn repaired(list: Box<dyn List>, version: i64, repair: Repair) -> Boxed<'static, Said> {
    let history = list.history().to_owned();
    let how = match repair {
        Repair::Done => "done",
        Repair::Undone => "undone",
    };
    Box::pin(async move {
        match list.repair(version, repair).await {
            Ok(true) => (
                vec![format!("{history}: migration {version} repaired as {how}")],
                None,
            ),
            Ok(false) => (
                Vec::new(),
                Some(format!(
                    "{history}: no migration {version} was begun and left unfinished; nothing changed"
                )),
            ),
            Err(error) => (Vec::new(), Some(format!("{history}: {}", told(&error)))),
        }
    })
}

#[cfg(test)]
mod tests;
