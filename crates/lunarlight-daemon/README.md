# lunarlight-daemon

Layer 3, edges: a program kept running by the machine it is on, by
systemd, launchd or Windows' Task Scheduler, for a person or for the
machine.

A tool that works beside its user, an agent or a server of one machine,
wants to be started with it and started again when it fails. Each system
has a manager for that, with a file format, a way to escape and a command
of its own, and each has names somebody else already uses.

What is here:

- `Daemon`, what is to run, said once: a `Name`, a program, its
  arguments and variables, where it runs, as whom, and when it is
  started again, a `Restart`.
- `systemd::unit`, `launchd::property_list` and `task::task`, which
  write it for each manager. They are functions of what they are handed
  and reach nothing, for a tool that writes a package's files.
- `Installer`, which installs a program with a `Manager`, says what
  is `Known` of it, and removes it, over the port of files and
  `Commands`, the port that runs the manager's program, with
  `DynCommands`. `lunarlight-daemon-std` runs them on a machine and
  finds the manager it has.
- `systemd::shown`, `launchd::printed` and `task::queried`, which
  read a manager's answer into a `State`.

## Whose a definition is

A definition says on its first line who wrote it, with a digest of the
rest, and a task in its `Source`. `Installer` writes over, stops and
removes only what carries its owner's mark. It leaves alone, and says so:

- a file without the mark, a link among them, as systemd masks a unit;
- a unit of the same name that a package brought, in another directory,
  and a job launchd read from another file;
- a file of the owner's that somebody changed since, unless
  `Installer::replacing_changes` says otherwise. Task Scheduler keeps a
  task in its own words, so a change to one is not seen.

## What each manager cannot do

What a manager has no way to do is refused as the definition is written,
and never left out in silence: Task Scheduler sets no variable, keeps no
output, starts nothing again that ended well, and gives up on a program
that failed 255 times. A person's own program runs as nobody else.

A person's program under systemd ends as they sign out, unless they are
allowed to linger: `loginctl enable-linger` is theirs or an
administrator's to say. launchd keeps an agent only while its person is
signed in at the machine itself, so one installed over SSH alone is
refused by it.

## Credentials

A definition may be read by others, and a command line is seen by every
user of the machine, so neither holds a credential: a program reads its
own from a file only its user reads. A `Debug` counts arguments and
variables and shows none.

```rust
use lunarlight_daemon::{Daemon, Name, Scope, launchd, systemd};

let owner = Name::new("acme")?;
let agent = Daemon::new(Name::new("nl.acme.agent")?, "/opt/acme/bin/agent")
    .described("Acme's agent")
    .arguments(["serve", "--title", "100% yours"]);

let unit = systemd::unit(&agent, &owner, Scope::User)?;
assert!(unit.starts_with("# Written by acme; sha256 "));
assert!(unit.contains(
    r#"ExecStart="/opt/acme/bin/agent" "serve" "--title" "100%% yours""#
));

let list = launchd::property_list(&agent, &owner, Scope::User)?;
assert!(list.contains("<string>100% yours</string>"));
```

With the `problem` feature, which is off by default, each error explains
itself as a `lunarlight_problem::Problem`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
