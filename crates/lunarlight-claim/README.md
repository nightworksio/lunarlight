# lunarlight-claim

Layer 3, edges: a lock held across processes, as a claim in a file that
says who holds it.

A job that two processes start at once, on one machine or on two that
share a disk, is done by one of them. A lock in memory does not reach the
other, and a file that is made as the work starts and removed as it ends
is still there after a crash. So a claim here names its holder, its
holder shows that it lives, and one whose holder is gone is taken over.

Which lock is which:

- `lunarlight-lock` is the lock inside one process: a wait for a turn
  between the tasks of one program, in memory, in the order they came.
- This crate is the lock between processes, kept in files through
  `lunarlight-files`' port, on a disk they all reach.
- `lunarlight-store`'s `Lease` is the lock between processes that share
  a store, such as a database.

What is here:

- `Claim`, one claim in a directory of its own. `Claim::take` asks
  once and `Claim::wait` for a bounded time; `Taken` says who holds
  it otherwise, or that somebody unknown does. `Claim::renew` keeps it, `Claim::during` does so
  beside a piece of work, and `Claim::release` lets it go, each by the
  `Held` only its holder has.
- `Fence`, the number a claim is held under, higher each time it is
  taken.
- `Record`, what a claim's file says, as text a person reads.
- `Presence`, the port that says whether a holder on this host lives,
  with `DynPresence`, its answer `Life`, and `Unasked` for a host
  that cannot say. `lunarlight-claim-std` implements it for a machine
  with a disk.
- `Watch`, how long a holder was silent, for a caller that looks on a
  schedule of its own.

## How a holder is known to be gone

Its host is asked first. A holder that lives keeps its claim, however
long it was silent, and one that is gone loses it at once. A process id
is never asked after, as the system gives it to another process later: a
presence is something the system lets go of as the process ends.

Where the host cannot say, as for a holder on another machine, a holder
is gone once a waiter saw its claim unchanged for the whole lifetime its
holder wrote. That takes a wait of at least that long: one look never
takes a claim over from a holder nobody can ask after.

A claim is taken from a holder that lives where a person says so, by
`Claim::seize` and the number they saw it held under. The one who held it
finds out at its next renewal, and its work is dropped then.

No clock is read. A waiter counts the time it slept, so a clock set back
keeps no claim alive and one set forward ends none.

## What the fence is for

No lock stops a holder that does not know it lost it. One that looked,
was the holder, and then slept with its machine past its lifetime,
writes as it wakes. So each write to what is guarded carries
`Held::fence`, and whoever keeps the guarded thing keeps the highest
fence with it and refuses a lower one, as `Fence::follows` says. A
guarded thing that keeps no fence is guarded but for that moment.

## On a network disk

A claim is as good as the disk's promise that of two that make one file
one succeeds. Files that cannot make it refuse the claim, so it is an
error there and never held by two. `lunarlight-files-std` asks the file
system for the step that makes it, and for a hard link where it has none,
as on NFS.

A file system with neither, as exFAT on a Mac, can have the name taken by an
empty file alone, which is filled after it. A crash between the two would
hold everybody off, so a claim there is refused, as
`FilesErrorKind::Unsupported` with the reason, before anybody holds it.

`Claim::reserving` takes it there all the same, for a caller who prefers a
claim that a person may have to free to none at all.

An empty file at the highest number, or one that holds a part of a claim, is
held by somebody unknown: `Taken::Unread`. Everybody reads it so, with
`reserving` or without, so the two never both hold a claim. It is somebody
who is making a claim this moment, or who crashed while they were.

No time and no silence frees it. A person who knows that nobody is at it says
so by `Claim::seize_unread` and the number the file has.

What another machine wrote is seen once the disk's cache lets it be, a
minute on some, so the lifetime is chosen well above that. Holders on other
machines are judged by their silence.

```rust
use std::time::Duration;

use lunarlight_claim::{Claim, Taken, Unasked};
use lunarlight_files::Below;
use lunarlight_testkit::{FakeFiles, StoppedTimer};

let timer = StoppedTimer::default();
let files = FakeFiles::new();
let directory = Below::new("locks/import")?;
let lifetime = Duration::from_secs(30);
let claim = Claim::new(&files, &timer, Unasked, directory, lifetime)?;

let Taken::Held(mut held) = claim.wait("the nightly import", lifetime).await? else {
    return Ok(());
};
let done = claim.during(&mut held, async { "imported" }).await?;
assert_eq!(done, Some("imported"));
assert!(claim.release(held).await?);
```

With the `problem` feature, which is off by default, each error explains
itself as a `lunarlight_problem::Problem`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
