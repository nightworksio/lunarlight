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
use lunarlight_log::Level;
use lunarlight_moth::{App, Hold, Runs, Then, Unheld, host_line};
#[cfg(feature = "queue")]
use lunarlight_moth_queue::AppQueues as _;
#[cfg(feature = "sql")]
use lunarlight_moth_sql::AppSql as _;
use lunarlight_port::Boxed;
use lunarlight_redact::Redactor;

use crate::error::{CommandError, RESERVED};
use crate::outcome::Outcome;

/// A fault of the application's, its type forgotten.
pub(crate) type Fault = Box<dyn Error + Send + Sync + 'static>;

/// What serves the application, its types forgotten: the host's.
type Serving<C, K> = Box<dyn FnOnce(App<C, K>) -> Boxed<'static, Result<(), Fault>> + Send>;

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
///   template, in the order they were added, and last its fallback, where
///   it has one.
/// - `jobs`, where the application has scheduled jobs: each, with the next
///   instant it is due at by the program's clock.
/// - `job NAME [--at INSTANT]`: the application started, and the job run
///   once, for the instant given in RFC 3339 or for the clock's now, as a
///   host runs it when its schedule fires.
/// - `letters list|again|forget`, where the application says where its
///   messages set aside are kept, with `moth-queue`'s
///   `AppQueues::keep_letters`: read, sent again and let go of there,
///   without starting the application.
/// - `migrate run|status|repair`, where the application keeps lists of
///   migrations, each given with its runner to `moth-sql`'s
///   `AppSql::migrate`: run, read and repaired through that runner, after
///   each step given with `AppSql::before_migrations`, without starting the
///   application. The program reads them from the application, so they are
///   given once, for its start and its commands alike.
/// - Each command of the application's own, added with [`Cli::command`]:
///   the application started, and the command handed its context and what
///   `clap` read of its arguments.
///
/// A command that does the application's work, a job or one of its own,
/// runs on the application started, its start steps run first, as a host
/// runs each request and job: what it reads was laid out by them. One that
/// reads what the application declares, its routes and its jobs, starts
/// nothing, and neither does `letters`, which asks the database alone, nor
/// `migrate`, which runs the migrations the start would.
///
/// It drives an application that holds a connection open, an
/// `App<C, Held>`, as it drives any other; its `serve` is then a host's
/// that holds one.
pub struct Cli<C, K: Hold = Unheld> {
    name: String,
    about: Option<String>,
    version: Option<String>,
    app: App<C, K>,
    clock: Box<dyn Clock + Send>,
    redactor: Option<Redactor>,
    serving: Option<Serving<C, K>>,
    own: Vec<Own<C>>,
}

/// Its name and its commands' names: the application, its host and its
/// migrations are theirs to show.
impl<C, K: Hold> fmt::Debug for Cli<C, K> {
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

impl<C: Send + Sync + 'static, K: Hold> Cli<C, K> {
    /// The program `name`, which drives `app`, reading the time from
    /// `clock`: what a job is run for where no instant is given, and what
    /// `jobs` counts the next instants from.
    ///
    /// Its lines of failure pass through a redactor of every rule that
    /// ships until it is given the application's with [`Cli::redactor`].
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        app: App<C, K>,
        clock: impl Clock + Send + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            about: None,
            version: None,
            app,
            clock: Box::new(clock),
            redactor: Redactor::builder().build().ok(),
            serving: None,
            own: Vec::new(),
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
    /// program says only why it stopped where it failed, through the
    /// redactor its other lines of failure pass through: the one given with
    /// [`Cli::redactor`], or one of the rules that ship.
    #[must_use]
    pub fn serve<F, S, E>(mut self, serve: F) -> Self
    where
        F: FnOnce(App<C, K>) -> S + Send + 'static,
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
        #[cfg(feature = "queue")]
        if let Some(letters) = crate::letters::command(self.app.letters()) {
            command = command.subcommand(letters);
        }
        #[cfg(feature = "sql")]
        if let Some(migrate) = crate::sql::command(self.app.migrating()) {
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
            ..
        } = self;
        match name.as_str() {
            "" | "serve" => match serving {
                Some(serving) => served(serving, app, redactor),
                None => unoffered("serve"),
            },
            "routes" => Box::pin(ready(routes(&app))),
            "jobs" => Box::pin(ready(jobs(&app, &*clock))),
            "job" => job(app, &matches, &*clock, redactor),
            #[cfg(feature = "queue")]
            "letters" => crate::letters::chosen(app.letters(), matches, redactor),
            #[cfg(feature = "sql")]
            "migrate" => crate::sql::chosen(app.migrating(), matches, redactor),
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

/// Whether the flag `id` of `matches` was given.
#[cfg(any(feature = "queue", feature = "sql"))]
pub(crate) fn flag(matches: &ArgMatches, id: &str) -> bool {
    matches
        .try_get_one::<bool>(id)
        .ok()
        .flatten()
        .copied()
        .unwrap_or_default()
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
pub(crate) fn failure(redactor: Option<&Redactor>, said: &str) -> Outcome {
    Outcome::failed(
        Vec::<String>::new(),
        [host_line(redactor, Level::Error, said)],
    )
}

/// `app` served by `serving` until it stops, and why it failed where it
/// did, through `redactor`: why a program could not serve is the line most
/// likely to quote its configuration.
fn served<C, K>(
    serving: Serving<C, K>,
    app: App<C, K>,
    redactor: Option<Redactor>,
) -> Boxed<'static, Outcome>
where
    C: Send + Sync + 'static,
    K: Hold,
{
    Box::pin(async move {
        match serving(app).await {
            Ok(()) => Outcome::done(Vec::<String>::new()),
            Err(fault) => failure(redactor.as_ref(), &told(&*fault)),
        }
    })
}

/// What `routes` says of the application's fallback, after its routes: every
/// method, of every path none of them matches.
const FALLBACK: &str = "* (every path no route matches)";

/// Each of `app`'s routes, its method and its path template, and its
/// fallback last, where it has one.
fn routes<C: Send + Sync + 'static, K: Hold>(app: &App<C, K>) -> Outcome {
    let routes = app
        .routes()
        .map(|(method, template)| format!("{method} {template}"));
    let fallback = app.has_fallback().then(|| FALLBACK.to_owned());
    Outcome::done(routes.chain(fallback))
}

/// Each of `app`'s jobs, with the next instant it is due at after `clock`'s
/// now, or that it is due at none.
fn jobs<C: Send + Sync + 'static, K: Hold>(app: &App<C, K>, clock: &dyn Clock) -> Outcome {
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
/// they give or for `clock`'s now, and then the work it keeps for after,
/// as the process stops once it is done. Its queues and its workflows are
/// the serving program's to run, so nothing is said of a command's leaving
/// them. A job it wakes is not run, as the command waits for no instant, and
/// its answer and the application's log say so.
fn job<C: Send + Sync + 'static, K: Hold>(
    app: App<C, K>,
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
        let app = app.start(Runs::everything()).await?;
        let fired = app.fire(&name, due?).await;
        afterwards(&app).await;
        let woken = match fired? {
            Some(wake) => {
                app.unwoken(&wake);
                format!(", and the job `{}` it was to wake is not run", wake.job())
            }
            None => String::new(),
        };
        Ok::<_, Fault>(format!("the job `{name}` ran{woken}"))
    };
    said(ran, redactor)
}

/// `app` started, and its command's `run` handed its context and
/// `matches`, and then the work it keeps for after.
fn owned<C: Send + Sync + 'static, K: Hold>(
    app: App<C, K>,
    run: Running<C>,
    matches: ArgMatches,
    redactor: Option<Redactor>,
) -> Boxed<'static, Outcome> {
    let ran = async move {
        let app = app.start(Runs::everything()).await?;
        let ran = run(Arc::clone(app.context()), matches).await;
        afterwards(&app).await;
        ran
    };
    said(ran, redactor)
}

/// The work `app` keeps for after it has answered, done now, whether what
/// came before passed or failed: a span or a mail a command kept is sent
/// before the process ends.
async fn afterwards<C: Send + Sync + 'static, K: Hold>(app: &App<C, K>) {
    if let Some(after) = app.afterwards(Then::Stops) {
        after.await;
    }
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
