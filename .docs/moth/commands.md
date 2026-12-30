# Commands

[`lunarlight-moth-cli`](../../crates/lunarlight-moth-cli/README.md)
builds the same application as a command-line program: its migrations,
its jobs, its routes, and commands of your own, written with `clap`.

## A command of your own

`Cli::command` adds a `clap` command whose handler is handed the
application's context and what `clap` read:

<!-- from: crates/lunarlight-moth-cli/src/lib.rs -->

```rust
use std::task::Poll;

use lunarlight_moth::App;
use lunarlight_moth_cli::{Cli, clap};
use lunarlight_testkit::StoppedClock;

async fn hello() -> &'static str {
    "hello"
}

let app = App::new(()).get("/hello", hello)?;
let greet = clap::Command::new("greet")
    .about("Greets someone")
    .arg(clap::Arg::new("who").required(true));
let cli = Cli::new("notes", app, StoppedClock::default()).command(greet, |_, matches| async move {
    let who = matches.try_get_one::<String>("who")?.cloned().unwrap_or_default();
    Ok::<_, clap::parser::MatchesError>(format!("hello, {who}"))
})?;

let Poll::Ready(outcome) = lunarlight_port::poll_once(cli.run(["notes", "greet", "Ada"])) else {
    return Err("a command that answers at once answers when it is first polled".into());
};
assert_eq!(outcome.code(), 0);
assert_eq!(outcome.out(), "hello, Ada\n");
```

## A program

A program's `main` opens the host, builds the application over what it
hands out, and gives both to a `Cli`, with the host's serving. The crate
doc sketches one on a native process, whose migrations run as it starts
and from `notes migrate run` alike:

<!-- from: crates/lunarlight-moth-cli/src/lib.rs -->

```rust
let host = Host::open(Config::from_secrets(&EnvSecrets::from_env()).await?).await?;
let migrations = migrations!("notes", "migrations", ["0001_notes.sql"])?;
let leases = Leases::new(host.kv("leases"), host.clock(), vec!["migrations".to_owned()], LIFETIME)?;
let kv = host.kv("leases");
let app = App::new(Context { store: host.store() })
    .before_migrations("leases", move || {
        let kv = kv.clone();
        async move { kv.lay_out().await }
    })
    .migrate(Migrator::new(host.store(), leases, host.timer(), "notes-1"), migrations)?
    .get("/health", health)?;
let outcome = Cli::new("notes", app, host.clock())
    .serve(move |app| host.serve(app))
    .run(std::env::args_os())
    .await;
std::io::stdout().write_all(outcome.out().as_bytes())?;
std::io::stderr().write_all(outcome.err().as_bytes())?;
Ok(ExitCode::from(outcome.code()))
```

## The program's own commands

| Command | What it does |
|---|---|
| `serve` | serves until the process is told to stop; the default where no command is named |
| `routes` | each route, its method and its template, and the fallback last |
| `jobs` | each scheduled job and when it is next due |
| `job NAME [--at INSTANT]` | runs one job once, for the instant given or now |
| `letters list [--queue QUEUE] [--text]` | the messages set aside, each with why, and what it says where `--text` asks |
| `letters again QUEUE ID` or `--all` | tries one, or all of a queue, again from the first try |
| `letters forget QUEUE ID --yes` | lets one go for good |
| `migrate run` | runs the migrations that have not run |
| `migrate status` | where each migration stands |
| `migrate repair VERSION --done` or `--undone` | marks one by hand, after a failure was looked at |

The `letters` commands read the tables your application names with
`app.keep_letters`: those of `SqlQueue` and of an [outbox](queues.md). Where
it keeps both, `--in queue` or `--in outbox` says which. Workers Queues and
SQS keep their dead letters in a queue of their own, which their own tools
read and move back.

Each `migrate` command takes `--history` to name one list, and runs
without starting the application. These names are the program's
(`RESERVED`), so no command of yours takes one.

## A project to start from

`moth` is a program of its own, the crate's example, which stands before
any application. Its one command writes a small, complete project into a
directory named for it:

<!-- from: crates/lunarlight-moth-cli/examples/moth.rs -->

```bash
cargo install --git https://github.com/nightworksio/lunarlight lunarlight-moth-cli --example moth
moth new field-notes
```

The name is the directory's and the crate's at once, so it is one both
take on every platform. A directory of that name that holds something is
left as it is.

`--host` names what serves the project: `tokio`, a native process, the
default; `workers`, Cloudflare Workers; `spin`; `lambda`, AWS Lambda; or
`fastly`, Fastly Compute. The application, `src/lib.rs`, is the same
file on each. `src/host.rs` holds what the host gives it and how the
host serves it, beside the files that host is run and deployed from.
[A first API](tutorial.md) walks through what it writes.

## Exit codes

| Code | When |
|---|---|
| `0` | the command did what it was asked, its answer on standard output |
| `1` | it failed; why is on standard error, passed through a redactor |
| `2` | the command line is not one of the program's, as `clap` says |

The specification is [moth.md](../spec/moth.md#commands).
