# lunarlight-daemon-std

Layer 3, edges, adapter: a program kept running by the manager of this
machine: `lunarlight-daemon`'s port over `systemctl`, `launchctl` and
`schtasks`, and which of them this machine has.

- `installer` is what installs, asks after and removes a program here,
  for one owner and one `Scope`: it finds the
  manager and the directory it reads.
- `StdCommands` is the `Commands` port: it runs the manager's program with
  each argument as it is and through no shell, with what it is to read, on
  a thread of its own, and ends one that takes too long.
- `ManagerError` is why there is none. With the `problem` feature, which is off
  by default, it explains itself as a `lunarlight_problem::Problem`.

```rust
use lunarlight_clock::Timer;
use lunarlight_daemon::{Daemon, Name, Scope};
use lunarlight_daemon_std::installer;

let installer = installer(Name::new("acme")?, Scope::User, timer)?;
let agent = Daemon::new(Name::new("nl.acme.agent")?, "/opt/acme/bin/agent");
installer.install(&agent).await?;
```

## Where the definitions are

| | a person's | the machine's |
|---|---|---|
| Linux, with systemd | `$XDG_CONFIG_HOME/systemd/user`, or `~/.config/systemd/user` | `/etc/systemd/system` |
| macOS | `~/Library/LaunchAgents` | `/Library/LaunchDaemons` |
| Windows | Task Scheduler's own | the same |

A task is handed to Task Scheduler through no file, on the input of
Windows' own shell: a file another program of the same person could change
before it is read would have the machine run what that program says.

`installer` makes a person's directory where it is not there. A Linux
that was not started by systemd, a container among them, and every other
system has no manager that is known here.

## What only a real machine proves

The definitions are held to vectors, and what is run in which order to
answers a test gives. That a manager takes them is shown by
`tests/live.rs`, which installs, asks after and removes a real program:
on Windows in CI, and on Linux and macOS where `LUNARLIGHT_DAEMON_LIVE`
is set, as it needs a person who is signed in and leaves a program
running if it is cut short.

No run shows that a program starts with the machine or the sign-in, which
takes one.

The manager's program is run, and waited for, on a thread of its own that
starts when the future is first polled: a manager may take a minute to stop
a program, and no thread of an async runtime sleeps through it. A future
made and dropped runs nothing.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
