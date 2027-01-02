# lunarlight-ledger

Layer 3, edges: which run of a scheduled job is due, and which of the
processes that share one SQL database runs it.

A program that runs in several processes at once, or is called on a
schedule on each instance of a platform, has each of them find the same
job due. So what runs is decided by the database, and not by the
process: a table, `lunarlight_cron`, holds for each job the instant its
schedule was last read up to.

A job whose schedule fired after that instant and no later than now is
due. Of the processes that find it due at once, the one that moves its
instant on from the one it read, in one statement whose `WHERE` holds it
to that instant, runs it. The others change nothing and run nothing.

A job that fell behind runs once, for the last instant it missed, and
does not run over and over to catch up. A job the table does not know
yet is written in at the instant it is first seen, and runs from its
next instant on, so a job added to a running program does not run at
once for an instant before it was added.

A job may run at a moment its program names instead, such as when the
next post is to appear. It is due once its moment came, and the table
holds the instant it last ran at, claimed as the run of a schedule is.
A moment a run left where it was is due again once the caller's pause
since that run has passed, and not each time a process looks.

A job may also be woken, asked to run at an instant beside those of its own
trigger. The table `lunarlight_wakes` holds each job and instant until a
process claims it by deleting the row, which one of those that find it come
does.

Whoever claims any run of a job takes away the wakes of it that have come
with the same claim, as that run does what they asked for: so a job woken
many times, or woken as its moment comes, runs once. A process that ends
leaves its wakes to the others, and to the next that starts.

The table does not grow without end. A job has at most `MOST_WAKES`, and
one more is refused as `LedgerError::Full`. Those of a job no program has,
as one a later version took out, are forgotten a day after they came, with
`Ledger::forget`.

A run is claimed before it begins, so it runs at most once: one that is cut
as its process ends is not run again for its instant or its wake. A moment
that run left where it was is due again, as any is.

An instant the table holds that is after now, written by a machine whose
clock is ahead, is not due until now reaches it: a process whose clock
is behind runs nothing another already ran.

A row the ledger does not write holds no other job back: one that names
no job is passed over and counted, and one that holds no instant is
refused for the job it names alone.

The ledger names no request, no application and no timer: a host reads
it on its own trigger, a cron of its platform's or a timer it sleeps on,
and runs what it claims.

With the `problem` feature, which is off by default, a `LedgerError`
explains itself as a `lunarlight_problem::Problem`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
