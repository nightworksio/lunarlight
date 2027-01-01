use std::io;
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use clap::{Arg, value_parser};
use jiff::tz::TimeZone;
use lunarlight_moth::Fired;
use lunarlight_schedule::{Cron, Schedule};
use lunarlight_secret::Secret;
use lunarlight_testkit::{StoppedClock, answered};

use super::*;

/// 2026-12-14T00:00:00Z, the instant the tests' clock reads.
const NOW: i64 = 1_797_206_400;

/// What the tests' application did, in order.
#[derive(Default)]
struct Kept(Mutex<Vec<String>>);

impl Kept {
    fn note(&self, text: impl Into<String>) {
        self.0.lock().unwrap().push(text.into());
    }

    fn notes(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

/// The tests' context: what the application did, which the test reads
/// after the program has run.
type Context = Arc<Kept>;

async fn hello() -> &'static str {
    "hello"
}

/// Every night at three, in UTC.
const NIGHTLY: &str = "0 3 * * *";

/// When `cron` fires, read in UTC.
fn utc(cron: &str) -> Schedule {
    Schedule::new(Cron::parse(cron).unwrap(), TimeZone::UTC)
}

/// An application over `kept`: two routes, a start step that notes it
/// ran, and the job `nightly`, which notes the second it was due at.
fn app(kept: &Context) -> App<Context> {
    let started = Arc::clone(kept);
    App::new(Arc::clone(kept))
        .starting("noted", async move {
            started.note("started");
            Ok::<_, io::Error>(())
        })
        .get("/hello", hello)
        .unwrap()
        .post("/notes/{id}", hello)
        .unwrap()
        .schedule(
            "nightly",
            utc(NIGHTLY),
            |context: Arc<Context>, fired: Fired| async move {
                let due = fired.due().duration_since(UNIX_EPOCH).unwrap().as_secs();
                context.note(format!("{} {due}", fired.name()));
                Ok::<_, io::Error>(())
            },
        )
        .unwrap()
}

/// The clock the tests read, at [`NOW`].
fn clock() -> StoppedClock {
    StoppedClock::at(Timestamp::from_second(NOW).unwrap())
}

/// The program `notes` of `app`.
fn cli(app: App<Context>) -> Cli<Context> {
    Cli::new("notes", app, clock())
}

/// What the command `args` name came to, the program's name first.
fn run(cli: Cli<Context>, args: &[&str]) -> Outcome {
    let args = std::iter::once("notes").chain(args.iter().copied());
    answered(cli.run(args)).unwrap()
}

/// A redactor that knows the password `hunter2`.
fn knowing() -> Redactor {
    Redactor::builder()
        .known(vec![Secret::new("hunter2".to_owned())])
        .build()
        .unwrap()
}

#[test]
fn its_help_lists_each_command_it_offers_and_starts_nothing() {
    let kept = Context::default();
    let help = run(cli(app(&kept)).about("Keeps notes"), &["--help"]);
    assert_eq!(help.code(), 0);
    assert_eq!(help.err(), "");
    let out = help.out();
    assert!(out.contains("Keeps notes"), "{out}");
    for command in ["routes", "jobs", "job"] {
        assert!(out.contains(command), "{command} in {out}");
    }
    // Neither a host nor a list of migrations was given.
    assert!(!out.contains("serve"), "{out}");
    assert!(!out.contains("migrate"), "{out}");
    assert_eq!(kept.notes(), Vec::<String>::new());
    let served = cli(app(&kept)).serve(|_| async { Ok::<_, io::Error>(()) });
    assert!(run(served, &["--help"]).out().contains("serve"));
}

#[test]
fn its_version_is_said_where_it_has_one() {
    let kept = Context::default();
    let version = run(cli(app(&kept)).version("1.2.3"), &["--version"]);
    assert_eq!(version.code(), 0);
    assert_eq!(version.out(), "notes 1.2.3\n");
    let none = run(cli(app(&kept)), &["--version"]);
    assert_eq!(none.code(), 2);
}

#[test]
fn a_program_that_does_not_serve_asks_for_a_command() {
    let kept = Context::default();
    let bare = run(cli(app(&kept)), &[]);
    assert_eq!(bare.code(), 2);
    assert_eq!(bare.out(), "");
    assert!(bare.err().contains("Usage"), "{}", bare.err());
    let unknown = run(cli(app(&kept)), &["nap"]);
    assert_eq!(unknown.code(), 2);
    assert!(unknown.err().contains("nap"), "{}", unknown.err());
    assert_eq!(kept.notes(), Vec::<String>::new());
}

#[test]
fn routes_lists_each_route_in_the_order_it_was_added_and_starts_nothing() {
    let kept = Context::default();
    let routes = run(cli(app(&kept)), &["routes"]);
    assert_eq!(routes.code(), 0);
    assert_eq!(routes.out(), "GET /hello\nPOST /notes/{id}\n");
    assert_eq!(routes.err(), "");
    assert_eq!(kept.notes(), Vec::<String>::new());
}

#[test]
fn routes_lists_the_fallback_after_every_route() {
    let kept = Context::default();
    let app = app(&kept).fallback(hello).unwrap();
    let routes = run(cli(app), &["routes"]);
    assert_eq!(routes.code(), 0);
    assert_eq!(
        routes.out(),
        "GET /hello\nPOST /notes/{id}\n* (every path no route matches)\n"
    );
}

#[test]
fn jobs_lists_each_job_with_the_next_instant_it_is_due_at() {
    let kept = Context::default();
    let jobs = run(cli(app(&kept)), &["jobs"]);
    assert_eq!(jobs.code(), 0);
    assert_eq!(jobs.out(), "nightly next 2026-12-14T03:00:00Z\n");
    assert_eq!(kept.notes(), Vec::<String>::new());
    let late = Cli::new("notes", app(&kept), StoppedClock::at(Timestamp::MAX));
    assert_eq!(
        run(late, &["jobs"]).out(),
        "nightly due at no instant left\n"
    );
}

#[test]
fn an_application_with_no_job_is_offered_no_command_of_jobs() {
    for command in ["jobs", "job"] {
        assert_eq!(run(cli(bare_app()), &[command]).code(), 2, "{command}");
    }
    assert!(!run(cli(bare_app()), &["--help"]).out().contains("jobs"));
}

/// An application of no route and no job.
fn bare_app() -> App<Context> {
    App::new(Context::default())
}

#[test]
fn a_job_runs_once_on_the_application_started_for_the_instant_given() {
    let kept = Context::default();
    let ran = run(
        cli(app(&kept)),
        &["job", "nightly", "--at", "2026-12-15T03:00:00Z"],
    );
    assert_eq!(ran.code(), 0, "{}", ran.err());
    assert_eq!(ran.out(), "the job `nightly` ran\n");
    assert_eq!(kept.notes(), ["started", "nightly 1797303600"]);
}

/// Work kept for after an answer, which notes it was done.
struct Afterwards(Context);

impl lunarlight_moth::After for Afterwards {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        let kept = Arc::clone(&self.0);
        Some(Box::pin(
            async move { kept.note(format!("after {then:?}")) },
        ))
    }
}

#[test]
fn a_job_and_a_command_do_the_work_kept_for_after_before_the_process_ends() {
    let kept = Context::default();
    let ran = run(cli(app_after(&kept)), &["job", "nightly"]);
    assert_eq!(ran.code(), 0, "{}", ran.err());
    let nightly = format!("nightly {NOW}");
    assert_eq!(kept.notes(), ["started", nightly.as_str(), "after Stops"]);
    let failing = Context::default();
    let app = App::new(Arc::clone(&failing))
        .after(Afterwards(Arc::clone(&failing)))
        .schedule("nightly", utc(NIGHTLY), |_, _| async {
            Err::<(), _>(io::Error::other("no disk left"))
        })
        .unwrap();
    assert_eq!(run(cli(app), &["job", "nightly"]).code(), 1);
    assert_eq!(failing.notes(), ["after Stops"]);
    let commanded = Context::default();
    let cli = cli(app_after(&commanded))
        .command(seed(), |context: Arc<Context>, _| async move {
            context.note("seeded");
            Ok::<_, io::Error>(String::new())
        })
        .unwrap();
    assert_eq!(run(cli, &["seed"]).code(), 0);
    assert_eq!(commanded.notes(), ["started", "seeded", "after Stops"]);
}

/// The application over `kept`, with work kept for after.
fn app_after(kept: &Context) -> App<Context> {
    app(kept).after(Afterwards(Arc::clone(kept)))
}

#[test]
fn a_job_runs_for_the_clock_s_now_where_no_instant_is_given() {
    let kept = Context::default();
    let ran = run(cli(app(&kept)), &["job", "nightly"]);
    assert_eq!(ran.code(), 0, "{}", ran.err());
    assert_eq!(kept.notes(), ["started", format!("nightly {NOW}").as_str()]);
}

#[test]
fn a_job_that_wakes_another_runs_and_the_other_is_said_to_be_left() {
    let app = App::new(Context::default())
        .schedule("nightly", utc(NIGHTLY), |_, fired| async move {
            Ok::<_, io::Error>(lunarlight_moth::Wake::at("tidy", fired.due()))
        })
        .unwrap();
    let ran = run(cli(app), &["job", "nightly"]);
    assert_eq!(ran.code(), 0, "{}", ran.err());
    assert_eq!(
        ran.out(),
        "the job `nightly` ran, and the job `tidy` it was to wake is not run\n"
    );
}

#[test]
fn a_job_the_application_does_not_have_or_an_instant_that_is_none_is_refused() {
    let kept = Context::default();
    let unknown = run(cli(app(&kept)), &["job", "weekly"]);
    assert_eq!(unknown.code(), 2);
    assert!(unknown.err().contains("weekly"), "{}", unknown.err());
    assert!(unknown.err().contains("nightly"), "{}", unknown.err());
    let unread = run(cli(app(&kept)), &["job", "nightly", "--at", "tomorrow"]);
    assert_eq!(unread.code(), 2);
    assert!(unread.err().contains("tomorrow"), "{}", unread.err());
    assert_eq!(kept.notes(), Vec::<String>::new());
}

#[test]
fn a_job_whose_application_does_not_start_says_why_through_the_redactor() {
    let kept = Context::default();
    let app = app(&kept).starting("database", async {
        Err::<(), _>(io::Error::other("cannot reach db as admin:hunter2"))
    });
    let failed = run(cli(app).redactor(knowing()), &["job", "nightly"]);
    assert_eq!(failed.code(), 1);
    assert_eq!(failed.out(), "");
    let err = failed.err();
    assert!(
        err.starts_with("error the start step `database` failed: cannot reach db as admin:"),
        "{err}"
    );
    assert!(!err.contains("hunter2"), "{err}");
    // The steps before the one that failed ran, and the job did not.
    assert_eq!(kept.notes(), ["started"]);
}

#[test]
fn a_job_that_fails_says_why_with_the_fault_beneath_it() {
    let kept = Context::default();
    let app = App::new(Arc::clone(&kept))
        .schedule("nightly", utc(NIGHTLY), |_, _| async {
            Err::<(), _>(io::Error::other("no disk left"))
        })
        .unwrap();
    let failed = run(cli(app), &["job", "nightly"]);
    assert_eq!(failed.code(), 1);
    assert_eq!(
        failed.err(),
        "error the job `nightly` failed: no disk left\n"
    );
}

/// The command `seed`, which notes how many it was asked to seed.
fn seed() -> Command {
    Command::new("seed").about("Seeds the notes").arg(
        Arg::new("count")
            .long("count")
            .value_parser(value_parser!(u32))
            .default_value("1"),
    )
}

#[test]
fn a_command_of_the_application_s_runs_on_it_started_with_what_clap_read() {
    let kept = Context::default();
    let cli = cli(app(&kept))
        .command(
            seed(),
            |context: Arc<Context>, matches: ArgMatches| async move {
                let count = matches
                    .try_get_one::<u32>("count")?
                    .copied()
                    .unwrap_or_default();
                context.note(format!("seeded {count}"));
                Ok::<_, clap::parser::MatchesError>(format!("seeded {count}"))
            },
        )
        .unwrap();
    assert!(run_help(&kept).contains("seed"));
    let seeded = run(cli, &["seed", "--count", "3"]);
    assert_eq!(seeded.code(), 0, "{}", seeded.err());
    assert_eq!(seeded.out(), "seeded 3\n");
    assert_eq!(kept.notes(), ["started", "seeded 3"]);
}

/// The help of a program of `kept` that has the command `seed`.
fn run_help(kept: &Context) -> String {
    let cli = cli(app(kept))
        .command(seed(), |_, _| async { Ok::<_, io::Error>(String::new()) })
        .unwrap();
    run(cli, &["--help"]).out().to_owned()
}

#[test]
fn a_command_of_the_application_s_that_fails_says_why_through_the_redactor() {
    let kept = Context::default();
    let cli = cli(app(&kept))
        .redactor(knowing())
        .command(seed(), |_, _| async {
            Err::<String, _>(io::Error::other("refused for hunter2"))
        })
        .unwrap();
    let failed = run(cli, &["seed"]);
    assert_eq!(failed.code(), 1);
    assert_eq!(failed.out(), "");
    assert!(
        failed.err().starts_with("error refused for "),
        "{}",
        failed.err()
    );
    assert!(!failed.err().contains("hunter2"), "{}", failed.err());
}

#[test]
fn a_command_of_the_application_s_whose_application_does_not_start_runs_not() {
    let kept = Context::default();
    let ran = Arc::new(Mutex::new(false));
    let marked = Arc::clone(&ran);
    let app = app(&kept).starting("database", async {
        Err::<(), _>(io::Error::other("unreachable"))
    });
    let cli = cli(app)
        .command(seed(), move |_, _| async move {
            *marked.lock().unwrap() = true;
            Ok::<_, io::Error>(String::new())
        })
        .unwrap();
    let failed = run(cli, &["seed"]);
    assert_eq!(failed.code(), 1);
    assert_eq!(
        failed.err(),
        "error the start step `database` failed: unreachable\n"
    );
    assert!(!*ran.lock().unwrap());
}

#[test]
fn a_command_named_as_one_of_the_program_s_own_or_twice_is_refused() {
    let kept = Context::default();
    let noop = |_, _| async { Ok::<_, io::Error>(String::new()) };
    for name in RESERVED {
        let refused = cli(app(&kept))
            .command(Command::new(*name), noop)
            .unwrap_err();
        assert_eq!(
            refused,
            CommandError::Reserved {
                name: (*name).to_owned()
            }
        );
    }
    let aliased = cli(app(&kept))
        .command(Command::new("start").alias("serve"), noop)
        .unwrap_err();
    assert_eq!(aliased.kind(), "reserved");
    let twice = cli(app(&kept))
        .command(seed(), noop)
        .unwrap()
        .command(Command::new("plant").alias("seed"), noop)
        .unwrap_err();
    assert_eq!(
        twice,
        CommandError::Repeated {
            name: "seed".to_owned()
        }
    );
    let named_as_an_alias = cli(app(&kept))
        .command(Command::new("plant").alias("sow"), noop)
        .unwrap()
        .command(Command::new("sow"), noop)
        .unwrap_err();
    assert_eq!(named_as_an_alias.kind(), "repeated");
}

#[test]
fn a_program_that_serves_hands_the_application_to_its_host_with_or_without_a_command() {
    for args in [&[][..], &["serve"][..]] {
        let kept = Context::default();
        let host = Arc::clone(&kept);
        let cli = cli(app(&kept)).serve(move |app: App<Context>| async move {
            host.note(format!("serving {} routes", app.routes().count()));
            Ok::<_, io::Error>(())
        });
        let served = run(cli, args);
        assert_eq!(served.code(), 0, "{args:?}");
        assert_eq!(served.out(), "", "{args:?}");
        assert_eq!(served.err(), "", "{args:?}");
        assert_eq!(kept.notes(), ["serving 2 routes"], "{args:?}");
    }
}

#[test]
fn a_host_that_stops_serving_with_an_error_says_why_through_the_rules_that_ship() {
    let kept = Context::default();
    let cli = cli(app(&kept)).serve(|_| async {
        Err::<(), _>(io::Error::other(
            "the address could not be bound: password=hunter2",
        ))
    });
    let failed = run(cli, &["serve"]);
    assert_eq!(failed.code(), 1);
    let err = failed.err();
    assert!(
        err.starts_with("error the address could not be bound: password="),
        "{err}"
    );
    assert!(!err.contains("hunter2"), "{err}");
}

#[test]
fn a_host_that_stops_serving_with_an_error_says_why_through_the_application_s_redactor() {
    let kept = Context::default();
    let cli = cli(app(&kept)).redactor(knowing()).serve(|_| async {
        Err::<(), _>(io::Error::other("the tenant hunter2 could not be served"))
    });
    let failed = run(cli, &["serve"]);
    assert_eq!(failed.code(), 1);
    let err = failed.err();
    assert!(err.starts_with("error the tenant "), "{err}");
    assert!(!err.contains("hunter2"), "{err}");
}

#[test]
fn a_command_that_clap_read_and_the_program_does_not_offer_is_refused() {
    let kept = Context::default();
    let unserved = answered(cli(app(&kept)).chosen(ArgMatches::default())).unwrap();
    assert_eq!(unserved.code(), 2);
    assert_eq!(unserved.err(), "the program has no command `serve`\n");
    let matches = Command::new("notes")
        .subcommand(Command::new("nap"))
        .try_get_matches_from(["notes", "nap"])
        .unwrap();
    let napped = answered(cli(app(&kept)).chosen(matches)).unwrap();
    assert_eq!(napped.code(), 2);
    assert_eq!(napped.err(), "the program has no command `nap`\n");
}

#[test]
fn its_debug_names_the_program_and_its_commands_and_nothing_of_the_application() {
    let kept = Context::default();
    let cli = cli(app(&kept))
        .command(seed(), |_, _| async { Ok::<_, io::Error>(String::new()) })
        .unwrap();
    assert_eq!(
        format!("{cli:?}"),
        "Cli { name: \"notes\", serves: false, commands: [\"seed\"], .. }"
    );
}

#[test]
fn the_words_of_an_error_are_followed_by_those_of_each_beneath_it() {
    let wrapped = Wrapped(io::Error::other("connection refused"));
    assert_eq!(told(&wrapped), "could not connect: connection refused");
    assert_eq!(told(&wrapped.0), "connection refused");
}

/// An error that holds another, as a host's does.
#[derive(Debug)]
struct Wrapped(io::Error);

impl fmt::Display for Wrapped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("could not connect")
    }
}

impl Error for Wrapped {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.0)
    }
}
