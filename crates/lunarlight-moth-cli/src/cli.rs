//! An application as a command-line program: its commands, read from the
//! program's arguments by `clap`, and the one the arguments name, run.

use std::error::Error;
use std::ffi::OsString;
use std::fmt;
use std::future::{Future, ready};
use std::sync::Arc;
use std::time::SystemTime;

use clap::builder::PossibleValuesParser;
use clap::{Arg, ArgMatches, Command};
use jiff::Timestamp;
use lunarlight_clock::Clock;
#[cfg(feature = "sql")]
use lunarlight_clock::Timer;
use lunarlight_moth::{App, Level, host_line};
#[cfg(feature = "sql")]
use lunarlight_moth_sql::{Migrations, Migrator, Sql};
use lunarlight_port::Boxed;
use lunarlight_redact::Redactor;
#[cfg(feature = "sql")]
use lunarlight_store::Kv;

use crate::error::{CommandError, RESERVED};
use crate::outcome::Outcome;
#[cfg(feature = "sql")]
use crate::sql::Lists;

/// A fault of the application's, its type forgotten.
pub(crate) type Fault = Box<dyn Error + Send + Sync + 'static>;

/// What serves the application, its types forgotten: the host's.
type Serving<C> = Box<dyn FnOnce(App<C>) -> Boxed<'static, Result<(), Fault>> + Send>;

/// What a command of the application's does, its types forgotten.
type Running<C> =
    Box<dyn FnOnce(Arc<C>, ArgMatches) -> Boxed<'static, Result<String, Fault>> + Send>;

/// A command of the application's: what `clap` reads of it, and what it
/// does.
struct Own<C> {
    command: Command,
    run: Running<C>,
}

/// An application as a command-line program, over `clap`: the same
/// application a host serves, driven from a terminal or a deploy's script.
///
/// It is made with [`Cli::new`] of the program's name, the application and
/// a clock, and given what else it offers with its builders; [`Cli::run`]
/// reads the program's arguments and runs the command they name.
///
/// The commands, each offered where it has something to act on:
///
/// - `serve`, where the program was given a host's serving with
///   [`Cli::serve`]: the application handed to it, as the host's own `main`
///   would. A program that serves serves where it is named no command, so
///   that the one program runs a deploy's other commands and is the
///   process that serves.
/// - `routes`: each route of the application, its method and its path
///   template, in the order they were added.
/// - `jobs`, where the application has scheduled jobs: each, with the next
///   instant it is due at by the program's clock.
/// - `job NAME [--at INSTANT]`: the application started, and the job run
///   once, for the instant given in RFC 3339 or for the clock's now, as a
///   host runs it when its schedule fires.
/// - `migrate run|status|repair`, where the program was given lists of
///   migrations with [`Cli::migrations`]: run through `moth-sql`'s runner,
///   which says where each stands and repairs one, without starting the
///   application.
/// - Each command of the application's own, added with [`Cli::command`]:
///   the application started, and the command handed its context and what
///   `clap` read of its arguments.
///
/// A command that does the application's work, a job or one of its own,
/// runs on the application started, its start steps run first, as a host
/// runs each request and job: what it reads was laid out by them. One that
/// reads what the application declares, its routes and its jobs, starts
/// nothing, and neither does `migrate`, which runs the migrations the
/// start would.
pub struct Cli<C> {
    name: String,
    about: Option<String>,
    version: Option<String>,
    app: App<C>,
    clock: Box<dyn Clock + Send>,
    redactor: Option<Redactor>,
    serving: Option<Serving<C>>,
    own: Vec<Own<C>>,
    #[cfg(feature = "sql")]
    lists: Lists,
}

/// Its name and its commands' names: the application, its host and its
/// migrations are theirs to show.
impl<C> fmt::Debug for Cli<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cli")
            .field("name", &self.name)
            .field("serves", &self.serving.is_some())
            .field(
                "commands",
                &self
                    .own
                    .iter()
                    .map(|own| own.command.get_name())
                    .collect::<Vec<_>>(),
            )
            .finish_non_exhaustive()
    }
}

impl<C: Send + Sync + 'static> Cli<C> {
    /// The program `name`, which drives `app`, reading the time from
    /// `clock`: what a job is run for where no instant is given, and what
    /// `jobs` counts the next instants from.
    ///
    /// Its lines of failure pass through a redactor of every rule that
    /// ships until it is given the application's with [`Cli::redactor`].
    #[must_use]
    pub fn new(name: impl Into<String>, app: App<C>, clock: impl Clock + Send + 'static) -> Self {
        Self {
            name: name.into(),
            about: None,
            version: None,
            app,
            clock: Box::new(clock),
            redactor: Redactor::builder().build().ok(),
            serving: None,
            own: Vec::new(),
            #[cfg(feature = "sql")]
            lists: Lists::default(),
        }
    }

    /// The program, which `--help` says `about` of.
    #[must_use]
    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = Some(about.into());
        self
    }

    /// The program, which `--version` says is of `version`.
    #[must_use]
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// The program, passing each line it says of a failure through
    /// `redactor`: the one the application's lines pass through, which
    /// knows the secrets it holds.
    #[must_use]
    pub fn redactor(mut self, redactor: Redactor) -> Self {
        self.redactor = Some(redactor);
        self
    }

    /// The program, serving the application with `serve` where it is told
    /// to: `serve` is handed the application, and answers once it stops
    /// serving.
    ///
    /// A host crate serves an application from a function of it, and that
    /// function is what is given here: on a native process, the one of an
    /// opened `lunarlight-moth-tokio` host, `move |app| host.serve(app)`. The
    /// host starts the application and says what it does itself, so the
    /// program says only why it stopped where it failed, through a
    /// redactor of the rules that ship, as a host does where it holds no
    /// application.
    #[must_use]
    pub fn serve<F, S, E>(mut self, serve: F) -> Self
    where
        F: FnOnce(App<C>) -> S + Send + 'static,
        S: Future<Output = Result<(), E>> + Send + 'static,
        E: Error + Send + Sync + 'static,
    {
        self.serving = Some(Box::new(move |app| {
            let serving = serve(app);
            Box::pin(async move { serving.await.map_err(|fault| Box::new(fault) as Fault) })
        }));
        self
    }

    /// The program, with `command` of the application's own, which `run`
    /// does: it is handed the application's context and what `clap` read of
    /// the command's arguments, once the application has started, and
    /// answers the text the program says on its standard output, or why it
    /// failed.
    ///
    /// `command` is `clap`'s, re-exported as [`clap`](crate::clap): its
    /// name, its arguments and its help are the application's to write.
    ///
    /// # Errors
    ///
    /// [`CommandError::Reserved`] where the command is named or aliased as
    /// one of the program's own, and [`CommandError::Repeated`] where as
    /// one of the application's added before.
    pub fn command<F, R, E>(mut self, command: Command, run: F) -> Result<Self, CommandError>
    where
        F: FnOnce(Arc<C>, ArgMatches) -> R + Send + 'static,
        R: Future<Output = Result<String, E>> + Send + 'static,
        E: Error + Send + Sync + 'static,
    {
        for name in names(&command) {
            if RESERVED.contains(&name) {
                return Err(CommandError::Reserved {
                    name: name.to_owned(),
                });
            }
            if self
                .own
                .iter()
                .any(|own| names(&own.command).any(|taken| taken == name))
            {
                return Err(CommandError::Repeated {
                    name: name.to_owned(),
                });
            }
        }
        let run: Running<C> = Box::new(move |context, matches| {
            let running = run(context, matches);
            Box::pin(async move { running.await.map_err(|fault| Box::new(fault) as Fault) })
        });
        self.own.push(Own { command, run });
        Ok(self)
    }

    /// The program, running, reading and repairing `migrations` through
    /// `migrator` with its `migrate` commands: the runner of `moth-sql`
    /// that `AppSql::migrate` runs them through as the application starts,
    /// over the same database.
    ///
    /// Each list is run in the order it was given, as each is a start step
    /// of its own in that order.
    ///
    /// # Errors
    ///
    /// [`CommandError::History`] where a list of the same history was
    /// given before.
    #[cfg(feature = "sql")]
    pub fn migrations<S, K, L, T>(
        mut self,
        migrator: Migrator<S, K, L, T>,
        migrations: Migrations,
    ) -> Result<Self, CommandError>
    where
        S: Sql + Send + 'static,
        K: Kv + Send + 'static,
        L: Clock + Send + 'static,
        T: Timer + Send + 'static,
    {
        self.lists.add(migrator, migrations)?;
        Ok(self)
    }

    /// The program, running `work` as the step `name` before each
    /// `migrate` command reads a migration: the store the migrations'
    /// leases are kept in, laid out, as the application lays it out with a
    /// start step before its migrations'. The steps run in the order they
    /// were added, what each answers is dropped, and the first that fails
    /// fails the command.
    #[cfg(feature = "sql")]
    #[must_use]
    pub fn preparing<T, E>(
        mut self,
        name: impl Into<String>,
        work: impl Future<Output = Result<T, E>> + Send + 'static,
    ) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        self.lists.prepare(name.into(), work);
        self
    }

    /// The command `args` name, run: what it came to.
    ///
    /// `args` are the program's arguments, its own name first, as
    /// `std::env::args_os` gives them, which the application's `main` reads,
    /// as a component never does. They are read before anything runs: the
    /// program's help, its version, and a command line that is not one of
    /// its own are answered at once, each as `clap` says it.
    ///
    /// A command that fails says why on the standard error, the error's
    /// own words and those of each error beneath it, which may quote what
    /// it connected to, each passed through the redactor; its code is `1`.
    pub fn run<I, A>(self, args: I) -> Boxed<'static, Outcome>
    where
        I: IntoIterator<Item = A>,
        A: Into<OsString> + Clone,
    {
        match self.command_line().try_get_matches_from(args) {
            Ok(matches) => self.chosen(matches),
            Err(error) => Box::pin(ready(Outcome::of(&error))),
        }
    }

    /// The program's command line as `clap` reads it: each command it
    /// offers, and the application's own.
    fn command_line(&self) -> Command {
        let serves = self.serving.is_some();
        let mut command = Command::new(self.name.clone())
            .subcommand_required(!serves)
            .arg_required_else_help(!serves);
        if let Some(about) = &self.about {
            command = command.about(about.clone());
        }
        if let Some(version) = &self.version {
            command = command.version(version.clone());
        }
        if serves {
            command = command.subcommand(
                Command::new("serve")
                    .about("Serves the application until the process is told to stop"),
            );
        }
        command =
            command
                .subcommand(Command::new("routes").about(
                    "Lists the application's routes, each its method and its path template",
                ));
        let jobs: Vec<String> = self.app.jobs().map(|(name, _)| name.to_owned()).collect();
        if !jobs.is_empty() {
            command = command
                .subcommand(
                    Command::new("jobs")
                        .about("Lists the application's scheduled jobs, each with the next instant it is due at"),
                )
                .subcommand(
                    Command::new("job")
                        .about("Starts the application, and runs one of its scheduled jobs once")
                        .arg(
                            Arg::new("name")
                                .value_name("JOB")
                                .required(true)
                                .value_parser(PossibleValuesParser::new(jobs))
                                .help("The job's name"),
                        )
                        .arg(
                            Arg::new("at")
                                .long("at")
                                .value_name("INSTANT")
                                .value_parser(instant)
                                .help("The instant the run is due at, in RFC 3339: now, unless it is given"),
                        ),
                );
        }
        #[cfg(feature = "sql")]
        if let Some(migrate) = self.lists.command() {
            command = command.subcommand(migrate);
        }
        for own in &self.own {
            command = command.subcommand(own.command.clone());
        }
        command
    }

    /// The command `matches` name, run. Where they name none, the program
    /// serves, as a program offers no command line without one unless it
    /// serves.
    fn chosen(self, mut matches: ArgMatches) -> Boxed<'static, Outcome> {
        let (name, matches) = matches.remove_subcommand().unwrap_or_default();
        let Self {
            app,
            clock,
            redactor,
            serving,
            own,
            #[cfg(feature = "sql")]
            lists,
            ..
        } = self;
        match name.as_str() {
            "" | "serve" => match serving {
                Some(serving) => served(serving, app),
                None => unoffered("serve"),
            },
            "routes" => Box::pin(ready(routes(&app))),
            "jobs" => Box::pin(ready(jobs(&app, &*clock))),
            "job" => job(app, &matches, &*clock, redactor),
            #[cfg(feature = "sql")]
            "migrate" => lists.chosen(matches, redactor),
            _ => match own.into_iter().find(|own| own.command.get_name() == name) {
                Some(own) => owned(app, own.run, matches, redactor),
                None => unoffered(&name),
            },
        }
    }
}

/// The name of `command` and each of its aliases.
fn names(command: &Command) -> impl Iterator<Item = &str> {
    std::iter::once(command.get_name()).chain(command.get_all_aliases())
}

/// The instant `text` writes in RFC 3339, as the machine's clock holds it.
///
/// # Errors
///
/// Where `text` is no instant, or one the machine's clock cannot hold.
fn instant(text: &str) -> Result<SystemTime, Fault> {
    Ok(SystemTime::try_from(text.parse::<Timestamp>()?)?)
}

/// What a command line that names a command the program does not offer
/// came to. `clap` refuses one before it is run, so a program says this
/// only where what `clap` read and what it runs part.
pub(crate) fn unoffered(name: &str) -> Boxed<'static, Outcome> {
    Box::pin(ready(Outcome::refused(format_args!(
        "the program has no command `{name}`"
    ))))
}

/// The words of `error` and of each error beneath it, in turn.
pub(crate) fn told(error: &(dyn Error + 'static)) -> String {
    std::iter::successors(Some(error), |&error| error.source())
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ")
}

/// The line `said` of a failure, through `redactor`, as the program says it
/// on its standard error.
fn failure(redactor: Option<&Redactor>, said: &str) -> Outcome {
    Outcome::failed(
        Vec::<String>::new(),
        [host_line(redactor, Level::Error, said)],
    )
}

/// `app` served by `serving` until it stops, and why it failed where it
/// did, through a redactor of the rules that ship: the program holds the
/// application no more.
fn served<C>(serving: Serving<C>, app: App<C>) -> Boxed<'static, Outcome>
where
    C: Send + Sync + 'static,
{
    Box::pin(async move {
        match serving(app).await {
            Ok(()) => Outcome::done(Vec::<String>::new()),
            Err(fault) => {
                let shipped = Redactor::builder().build().ok();
                failure(shipped.as_ref(), &told(&*fault))
            }
        }
    })
}

/// Each of `app`'s routes, its method and its path template.
fn routes<C: Send + Sync + 'static>(app: &App<C>) -> Outcome {
    Outcome::done(
        app.routes()
            .map(|(method, template)| format!("{method} {template}")),
    )
}

/// Each of `app`'s jobs, with the next instant it is due at after `clock`'s
/// now, or that it is due at none.
fn jobs<C: Send + Sync + 'static>(app: &App<C>, clock: &dyn Clock) -> Outcome {
    let now = clock.now();
    Outcome::done(
        app.jobs()
            .map(|(name, schedule)| match schedule.next_after(now) {
                Some(at) => format!("{name} next {at}"),
                None => format!("{name} due at no instant left"),
            }),
    )
}

/// `app` started, and the job `matches` name run once, for the instant
/// they give or for `clock`'s now.
fn job<C: Send + Sync + 'static>(
    app: App<C>,
    matches: &ArgMatches,
    clock: &dyn Clock,
    redactor: Option<Redactor>,
) -> Boxed<'static, Outcome> {
    let name = matches
        .try_get_one::<String>("name")
        .ok()
        .flatten()
        .cloned()
        .unwrap_or_default();
    let due = match matches.try_get_one::<SystemTime>("at") {
        Ok(Some(at)) => Ok(*at),
        _ => SystemTime::try_from(clock.now()),
    };
    let ran = async move {
        let app = app.start().await?;
        app.fire(&name, due?).await?;
        Ok::<_, Fault>(format!("the job `{name}` ran"))
    };
    said(ran, redactor)
}

/// `app` started, and its command's `run` handed its context and
/// `matches`.
fn owned<C: Send + Sync + 'static>(
    app: App<C>,
    run: Running<C>,
    matches: ArgMatches,
    redactor: Option<Redactor>,
) -> Boxed<'static, Outcome> {
    let ran = async move {
        let app = app.start().await?;
        run(Arc::clone(app.context()), matches).await
    };
    said(ran, redactor)
}

/// What `work` came to: its answer on the standard output, or why it
/// failed on the standard error, through `redactor`.
fn said(
    work: impl Future<Output = Result<String, Fault>> + Send + 'static,
    redactor: Option<Redactor>,
) -> Boxed<'static, Outcome> {
    Box::pin(async move {
        match work.await {
            Ok(out) => Outcome::answered(out),
            Err(fault) => failure(redactor.as_ref(), &told(&*fault)),
        }
    })
}

#[cfg(test)]
mod tests;
