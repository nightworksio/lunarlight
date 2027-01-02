# Lunarlight — specification, L3 edges that carry an application's work

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the edges an
application's own work runs over; the others are in [L3 edges](l3.md),
[L3 edges that keep data](l3-storage.md) and [L3's edge of
sign-in](l3-signin.md).

[Moth](moth.md) joins each to
an application, and a program takes each with no crate of Moth, as
[Moth's engines](moth-engines.md) says.

## L3 `lunarlight-queue` (Rust only)

- A queue of messages of an application's own type. A message is written as
  JSON through `json` and read back, sent under an id through the `Sender`
  port, and handed to its queue's handler with that id and the number of
  its try.
- **An event.** Every queue, the table among them, carries a message as an
  event of CloudEvents 1.0 in its JSON format, through `cloudevents`: the
  message's id, the message as its data, and a `source` and a `type` the
  application names once for each queue, in its `Envelope`. Nothing makes
  one up from a type's name. No `time` is written, as a queue has no clock.
- **What a consumer takes.** An event of its queue's type, or of one its
  envelope takes as well, whoever wrote it. One of another type is tried
  again as a failure that may pass is, since the next consumer may be of a
  later version, and set aside `unknown` after its last try. What is no event,
  or whose data is no such message, is set aside `unreadable` at once. An
  event with no data is read as `null`, and data in base64 as the JSON its
  bytes are.
- **Ids of two systems.** CloudEvents holds an id to one source. An event
  of its queue's source is known by its own id, where a message may have
  it, and any other by the SHA-256, in hexadecimal digits, of its source, a
  line feed and its id, so one system's event is never taken for another's.
- **A trace.** A message carries the W3C Trace Context of the span it is
  sent from, as CloudEvents' distributed tracing extension, where its
  sender gives one, and a handler is handed it. A `tracestate` past 512
  bytes is left out whole.
- **Its size.** A message is refused unsent past a mebibyte of JSON, or
  nested past 128 deep. The event costs 59 bytes beside its id, its source
  and its type, 72 for a trace, and at most 528 for a `tracestate`. That
  counts to what a host's queue holds: 128 kB of Workers Queues, a mebibyte
  of SQS.
- **A dead letter.** Where dead letters are a queue of their own, a letter
  is the event itself with `deadqueue`, `deadattempts`, `deadaside` and
  `deadreason` among its extensions, so that moved back it is the message
  it was. A body that is no event is the data of one of the type
  `io.nightworks.lunarlight.queue.unread`, from its queue's name.
- The handler answers that the work was done, or a `WorkError` of `pace`'s:
  that it failed in a way that may pass, naming its wait or not, or that it
  never will. A handler whose work was a request answers as `pace` decides
  whether that request would be sent again.
- `Queues` holds a consumer for each queue by its name, a name taken once.
  Whatever is handed a delivery hands it on with the name of its queue, and
  does what the `Verdict` says: lets the message go, delivers it again
  after a wait, or sets it aside.
- A message that failed in a way that may pass is tried again after
  `backoff`'s doubling wait, spread at random, or after the wait it named.
  A queue tries each message five times, half a minute apart at first,
  unless it says otherwise.
- A message is set aside after its last try, and at once where it never
  will pass, cannot be read as its queue's message, or names a wait longer
  than its queue waits. It keeps the reason, 2048 characters of it at most,
  as a sender's error keeps a queue's words.
- A message is delivered at least once. Its id names the work and not the
  sending: a message sent twice under one id is handled once, by the table
  where the queue is one, and through a mark `Once` keeps in a store's `Kv`
  where the queue cannot tell.
- Each mark is listed under the day it was written as well, so that the
  marks older than a queue keeps a message are let go of a day at a time,
  and never read all at once. A mark dated by a clock that is behind moves
  back the first day not yet let go of, so every mark is let go of in the
  end. One call walks 400 days at most, and says whether more are left.
- `SqlQueue` is a queue in the table `lunarlight_queue` of a store's `Sql`.
  A consumer claims a batch of the messages that are due, each for a while,
  in one statement that holds it to messages still due, so that two
  consumers never take one message. A message whose consumer stopped is due
  again once that while is over, its try counted, and a consumer writes
  what came of a message only where its claim still holds.
- **A claim's number.** Each claim of a row counts its `claims` up by one,
  and what came of the message is written only where the number is still the
  claim's. It never starts over: a message taken up again counts its tries
  from none and its claims on, and one let go of and sent again begins at
  the instant it is sent. The column is the second migration of each table,
  the outbox's too, and a row stored before it begins at 0. A consumer of a
  program without the column counts no claim, so it is stopped before the
  migration runs: beside one, two consumers may each write what came of one
  message.
- **What is done is let go of.** A message that is done keeps its row,
  without its body, for a day or what `SqlQueue::remembering` says, so that
  one sent again is known. The transaction that says a message is done
  deletes the two oldest rows done longer ago, so the table holds no more of
  them than are done in that while. `forget` deletes all of them at once.
- Messages are claimed in the order they are due and handed over in the
  order they were sent, but two consumers handle their batches at once, so
  the table is not first in, first out.
- **A queue the program keeps.** `Backlog` is the port a host polls:
  a claim, its verdict, the messages set aside, and those done forgotten.
  `SqlQueue` is one. `KvQueue` is one over a store's `Kv`, for a host with no
  database, and `MemoryQueue` is that over `MemoryKv`, whose `lasts` answers
  `false`: a stop loses what it holds. `queue_conformance` of `testkit` holds
  each to the same promises.
- **In a key-value store.** A message is one value under its queue and its
  id, moved on by conditional writes alone. Each message that waits has an
  entry beside it, a key that starts with the instant it is due, so a claim
  reads the entries up to the first that is not due and the messages it
  claims: it costs what it claims, however long the queue. The message is
  written first and its entry after; an entry that leads to no message
  waiting under it is let go of by the claim that reads it, and each claim
  looks over a batch of messages and writes an entry that is missing. A
  sending of several writes them one by one, and is safe to make again.
- **A value that is no message.** One another program wrote among a queue's
  messages, or one cut short, stops no claim: it is listed among those set
  aside as `unreadable`, with no body, until it is discarded.
- **Room in a value.** A store bounds a value, so a message is refused as it is
  sent where it leaves less than 512 bytes of the largest, and the reason it is
  set aside for is cut to what is left. A store that refuses to have a try
  counted stops no claim: the others are handed over, and the message is set
  aside as `lapsed`, with its body. Spin's store and Fastly's name no largest
  value, so there the host refuses a sending, and a reason it refuses is left
  out.
- **A poll goes on.** A verdict that was refused, or a queue that could not be
  claimed from, holds up no other. Where the store went away, the rest of the
  batch is not handled, and is due again with a try spent; the next queue is
  polled. The first failure is answered once every queue was.
- **What is done is let go of.** A message that is done leaves a mark there,
  for a day, an hour in memory, or what `KvQueue::remembering` says. A claim
  that finds messages due looks at twice as many marks as it hands messages
  over, from a place the store keeps, and deletes the old ones. So the marks
  stay within about twice those of that while; `forget` clears the rest.
- **A partition for each queue.** Each key of a `KvQueue` begins with its
  queue's name, so a store that makes a key's first part its partition, as
  DynamoDB's does, keeps each queue in one of its own. `KvQueue::names` reads
  every queue's name from a small index under `lunarlight-queue`, written
  before a queue's first message and never let go of.
- **One consumer.** That holds where of several writers one wins, which
  `Kv::one_wins` says. `KvQueue::new` refuses a store that does not say it,
  as `unproven`. `KvQueue::shared` takes one all the same: two consumers may
  be handed one message at once, which its handlers are then to bear.
- **Nothing done again.** `KvQueue::new` asks for a store that is `Current`. A
  consumer settles a message by the claim it reads back, and an id sent again
  is known by its mark: over old reads neither is seen, and work that is done
  is done again. `KvQueue::shared` asks for no such store.
- **A queue for each of many.** Whoever keeps a queue for each of many
  things, known by how their names begin, asks `SqlQueue::due` which of them
  has a message due, the one due longest first. `SqlQueue::rest` holds back
  all that waits in one queue, no try of it counted, where the place its
  messages go to is known to be down.
- **Sent with its data.** `SqlQueue::statement` is the statement that sends
  a message, which an application runs in the transaction that saves the
  data it belongs to, so that both are kept or neither.
- **An outbox.** Where the queue is the host's own, `Outbox::statement`
  writes the message to the table `lunarlight_outbox` in that transaction,
  and a relay, `Outbox::run`, sends it from there: what an application runs
  from a job it schedules, in at most as many batches as it says.
- **In order about one thing.** Each message in an outbox names the thing it
  is about, and only the first still there about a thing is claimed, so
  those about one thing are sent in the order they were written, each once
  the one before was taken. What waits holds up nothing about another
  thing. In what order they are handled is their queue's, and none of the
  queues here keeps one.
- **Written in turn.** The order is the one the transactions committed in.
  SQLite has one writer at a time. In Postgres a row draws its place before
  its transaction commits, so the statement that writes a message first
  takes `pg_advisory_xact_lock` on its queue and what it is about, held to
  the transaction's end: two transactions about one thing wait for each
  other, and no others do.
- **Relays at once.** A relay claims a message for a while in one statement,
  as a consumer does, and lets go of it once its queue took it. One that
  stops between the two has it sent again under its id: once at least. A
  queue that cannot be reached is asked again after a wait of five seconds,
  doubled up to a quarter of an hour, and never given up; a message its
  queue refuses is set aside with the queue's words, and holds up nothing.
- **One event, several receivers.** `Receivers` lists them in one place:
  each a queue of its own, its tries and its handler. A `Topic` sends the
  event to each, under one id, so each is tried again and set aside alone
  and one that fails holds up no other. Where one queue cannot be reached
  the others are sent it all the same, and the failure is answered. None is
  discovered. A receiver added later is sent the events from then on, and
  none from before.
- What is set aside, in the table or the outbox, is read a bounded number at
  a time, taken up again or let go of by its id. `Letters` holds those of
  both tables for an operator's tools, whatever their database.
- Nothing prints a message. `testkit`'s `FakeSender` keeps what it is sent.
- `vectors/queue/` holds the event a message is sent as, what is read of
  another system's, and the letter one is set aside as, byte for byte: a
  program of another language may stand at either end.
- What each refusal says is a message of the crate's catalog. The reason a
  queue or a message gives is private in it.

## L3 `lunarlight-sql` (Rust only)

`sql` runs the SQL an application writes over the store's `Sql` port, so
over every database a host has one for, and builds no query of its own.

- **One text.** A statement names its parameters `$1`, `$2` and on in
  every dialect, and SQLite, D1 and Spin's SQLite are handed them as
  `?1`, `?2`. A `$` in a string, a quoted name, a comment or a body
  between dollar quotes is text, as `store`'s `scan` reads it. A
  statement given a value it names no parameter for, or naming one it is
  given no value for, is refused before it is sent, so it is refused
  alike on every host.
- **Typed values.** A value is bound by its Rust type: an integer, a
  `bool` as `1` or `0`, text, bytes, and `NULL` for `None`. A row is read
  as a tuple of such types, and a column that holds another kind is
  refused by its number, never by what it holds. One value of one row is
  a `scalar`.
- **Rows by name.** A struct of the application's is read from a row by
  the names of its columns, through a trait it implements by hand, a
  line for each field, which `moth-derive` can write. The names are those
  the port's answer carries, as the database reports them: the name a
  column is written as, the one `AS` gives it, and each column of a `*`
  by its own, so no order of a statement's columns is depended on. A
  name is compared whatever the case of its ASCII letters. Rows whose
  answer names no column are refused `unnamed`. Of a row, a field that
  names no column is `missing`, one that names two `twice`, one read
  twice `taken`, a `NULL` read as a type that is no `Option` `null`, and
  a value of another kind `mistyped`, each by the column's name and
  never by what it holds.
- **Pages.** A page by its number holds the number to at least 1 and
  its size to at least 1 and at most what the application allows, and
  gives what a `LIMIT` and an `OFFSET` are bound with. A page by a
  cursor begins after the values the row before it is ordered by. Each
  binds the `LIMIT` to one row more than a page and reads that row as
  more to follow. Neither writes SQL, so both are the same in every
  dialect. A page is answered as `items`, `page`, `per_page`, `more`
  and a `total` where one was counted, and a page by a cursor as
  `items` and the `next` cursor where more follow, each written through
  `serde` and described for a contract by a JSON Schema the crate gives.
- **A cursor.** Its values are written one after the other, each by its
  kind: `0` for `NULL`; `1` and an integer's eight bytes, the highest
  first; `2` or `3`, a length in four bytes, the highest first, and the
  bytes of a text or of bytes. Its tag is the HMAC-SHA256, under the
  application's key, of `lunarlight-sql.cursor.v1`, a zero byte,
  the length of the query's name in eight bytes, the name, and the
  values. The cursor is the values and the tag in base64url without
  padding. One longer than 1024 characters is `long`, read or made; one
  that is no base64url or shorter than its tag `unreadable`; one whose
  tag does not hold, as it was changed or made under another key or for
  another query, `forged`; and one that holds with other values than the
  query reads `unfit`. It is signed and not sealed. `sql` is Rust alone,
  and a client hands a cursor back as it got it. `vectors/sql/` holds
  its bytes, so that a cursor is read by every build after the one that
  made it, and by a service of another language that shares the key.
- **Rows for a test.** A factory holds the `INSERT` the application
  wrote and, for each of its parameters in order, a name and what makes
  its value: one every row has, one a test sets by the name, or one made
  for each row from its number and bytes drawn through `rand`'s port.
  A name given twice is `twice` and a value set for no column
  `unknown`, each said when rows are asked for; a source with no bytes
  fails them as `random`. The rows are made before anything is sent and
  inserted in one transaction, so a seeded source makes the same rows
  in every run, over a scripted database as over SQLite in memory.
- **Migrations.** A migration is a version, a name and a file of
  statements, as `0001_notes.sql`, embedded in the program as it is
  built, with the SHA-256 of its text, each `\r\n` read as `\n`, kept as
  64 lower-case hexadecimal digits. A list of them has a name, its
  history, so that each part of an application with tables of its own
  keeps a list in one database.
- **Running them.** A run takes the list's lease (P9.97): of the copies
  of an application that start together one runs the migrations, and
  the others wait for it and then find them run. The lease is kept in a
  store's `Kv`, which is laid out before the run: where it is a table of
  the database, by a step the application gives before its migrations,
  which a start and a command each run first. Each
  migration runs in a
  transaction of its own with its row in `lunarlight_sql_migrations`,
  written first, so none runs twice. No migration runs where one that ran was
  changed, which is refused by its name; where one ran that the program
  does not list; where one that has not run is below one that has,
  unless the runner is told to run such a one, which then runs with the
  others that have not, in the order of their versions, and is named out
  of order until it has; or where one begins or ends a transaction of its
  own.
- **A migration that fails.** It is rolled back with its row where the
  database rolls back a change of its layout, as Postgres and SQLite do.
  A runner told that its database keeps such a change records a
  migration as begun before it runs it, reports one that fails as begun,
  and runs none until an operator has repaired it as undone or as done.
  A write whose answer is lost is read back from the record: a migration
  done as it is written is done, and one recorded as begun stops the run
  as begun, since its statements are not known to have run. A record
  that cannot be read back after a migration failed tells neither: the
  error says whether it was kept is not known (`Kept::Unknown`, with the
  read's error), never that nothing was, and the next run reads the
  record again. A run that
  stops, at a migration that fails or at a fault of its database or its
  lease, names in its error those it ran before, which are kept.
- What each refusal says is a message of the crate's catalog, and
  `Field::wanted` answers one: what a column was to hold.

## L3 `lunarlight-ledger` (Rust only)

Which run of a scheduled job is due, and which of the processes that
share one SQL database runs it. A host reads it on a trigger of its own,
a platform's cron or a timer, and runs what it claims.

- **The table.** `lunarlight_cron` holds, by the job's name, the instant
  its schedule was read up to, in milliseconds since the Unix epoch. It is
  laid out by `store`'s `migrate` under the history `lunarlight-cron`.
- **Due.** A job is due for the last instant its `When` fires at after
  that instant and no later than now. A job that fell behind runs once,
  for the last instant it missed, which is found by halves and not by stepping
  through each. An instant held that is after now, from
  a clock that is ahead, is not due until now reaches it.
- **Claimed once.** A take moves the job's instant to now in one `UPDATE`
  whose `WHERE` holds it to the instant it read. The caller that moved it
  runs the job; any other that read the same instant changes nothing.
- **Met.** A job the table does not know is written in as read up to now,
  with `ON CONFLICT DO NOTHING`, and runs from its next instant on. A
  host that starts writes its jobs in, so the first instant after a start
  is not lost.
- **A moment.** A job of a moment its program names is due once it came,
  where no run began since. Its row holds the instant it last ran at, or an
  instant before every other where it never ran, and a run is claimed as
  above. A moment a run left where it was is due again after the pause the
  caller names.
- **A wake.** A job asked to run at an instant beside its own trigger's is a
  row of `lunarlight_wakes`, its name and the instant in whole milliseconds,
  rounded up, until a caller claims the run by deleting it. One run does what
  every wake that has come by it asked for, and is handed the last of their
  instants. A claim of a schedule's run or a moment's deletes those wakes in
  its own transaction, so a job that is due both ways runs once.
  Only the wakes due by the instant a caller names are read.
- **Wakes do not gather.** A job has at most `MOST_WAKES` of them, 1,024, and
  one more is refused as `full`. `forget` takes away those of a job its caller
  has not that came a day ago or longer: another version of the program that has
  the job may run beside it until then.
- **At most once.** A run is claimed before it begins, so one cut as its process
  ends is not run again for its instant or its wake. A moment it left where it
  was is due again.
- **Every instant written reads back.** The last part of a millisecond a
  `Timestamp` holds is a wake's last whole one. A job whose row holds an
  instant no `Timestamp` holds is met anew where it has a schedule, and never
  ran where it has a moment, as now would never reach it.
- **An unreadable row holds no other back.** A row that names no job, and a wake of no
  instant, are passed over and counted. A job whose own row holds no instant
  is refused as `row`, and it alone.
- **A fault.** A table that cannot be made is refused as `layout`, and a read
  or write that fails as `store`. A run whose claim failed is not run, and is
  due at the next take.
- A `LedgerError` is `layout`, `store`, `row` or `full`. Behind the
  `problem` feature it explains itself as a `Problem`: what became of the
  job, and what whoever runs the program does about it. What it says is a
  message of the crate's catalog, with the database's fault withheld, and
  `sentence()` is the same without the fault.
- `vectors/ledger/` holds which instant is due and what takes in turn come
  to, of a schedule, of a moment and of wakes.

## L3 `lunarlight-workflow` (Rust only)

`workflow` runs work in steps that survives a restart. A workflow is a
name, the type of its input, and a body, an async function of its steps
and its input. An instance of one is started through the port `Instances`
under an id, once: an instance started again under its id is the one
started first.

- **Steps.** A body does its work through its steps. A step's work runs
  once the step is asked for and has no record, and its value, written
  through `store`'s `Record`, is recorded before the step answers it. A
  run after a restart calls the body from its start: each step recorded
  answers its value, and the first that was not does its work. So a body
  asks for its steps in the same order on every run, and does nothing
  outside them that must not be done twice. Steps of one name are
  counted, so a step in a loop is one for each turn.
- **Tries.** A step's work that failed in a way that may pass is tried
  again after `backoff`'s doubling wait, spread at random, or after the
  wait it named, five times unless the step says otherwise, by the rule
  `pace`'s `Tries::decide` holds for a queue's message as well. Each
  try is a step of its own, and so is each wait, so a restart between
  two tries waits the rest of the wait. A step that fails for good, at
  its last try, or naming a wait past twelve hours, the longest a
  queue's message waits, fails its instance, which keeps the reason,
  every credential in it withheld. A workflow's own sleep is a step as
  well.
- **At least once.** A step's work is done at least once: a runner that
  stops after the work and before its record leaves the work to be done
  again. Each try has a key, of its workflow, its instance, the
  instance's start, its step and the number of its try, and work that
  must not be done twice is keyed by it. The start is the same on every
  run of one start of an instance and another for each start, a draw
  the engine keeps in the instance's record, and on Workers the instant
  the platform made the instance at, so an instance forgotten and
  started again under its id never reuses a key.
- **Two versions.** An instance outlives the version that started it, and
  while one is rolled out a copy of the version before may run it. So an
  application reads what is new in one deployment and writes it in the next.
- **What a version cannot read.** An input, a step's value, or an instance of
  a workflow the application has not, leaves the instance open, and never fails
  it: no version knows whether another that reads it is live. `Workflows::unread`
  says how long a run waits before it comes back, from a minute to six hours
  unless told otherwise.
- **The passes over it.** `Journal::unread` keeps them, and tells an operator at
  each which instance waits, for what, and on which pass, and never a value. The
  engine counts them in the instance's record, and from the first again once a
  version read it. Workers records each as a step, and counts from the first
  again where a run comes an hour after its last wait was over. No recorded
  step's work is done again meanwhile, and a try's key stays the same.
- **Steps asked for at once.** Where one sleeps, it holds its stop back until
  every branch of the body sleeps or came to its end, all that is under way
  polled together. The next run is due at the earliest instant any waits for.
- **A failure beside other work.** A step that failed for good, or whose record
  is out of reach, is handed to the body once the tries under way are recorded.
  Nothing is begun meanwhile, and no sleep is waited for.
- **What ends an instance.** A value or a failure does, in a run in which the
  body was handed no stop. After one no step begins, and the run comes to it
  whatever the body answers. A failure that was recorded is answered the same in
  the next run. A branch the body let go of before it was handed its stop holds
  nothing. A platform that waits itself hands on no stop but what it threw.
- **What nobody asked for.** A record of a step the body does not ask for is
  passed over, and a step renamed is done again. Where an instance came to its
  end beside such records, the engine names their steps, to
  `run_due_saying` and in `Engine::unasked`, and fails nothing. A platform with
  workflows of its own does not tell a run what it recorded, so no other host
  says it.
- **Workflows a version has not.** A pass runs the instances of the workflows it
  is given, so one of another name waits for a version that has it. A start
  keeps the name of its workflow, and a pass reads those names: once an hour it
  counts what is due under each it was not given, and `run_due_saying` tells
  the names, their number and the workflows it was given in one sentence, from
  one runner alone. An instant kept further off than an hour is of a clock that
  is ahead, and holds nobody back.

A host with workflows of its own gives its own `Instances` and `Journal`.
Any other runs `Engine`, over the store's `Kv`.

The engine keeps each open instance in the store's `Kv` with the
instant it is due at, and each step's record at a key of its own,
written once. Beside it is an entry in an index by that instant, which
the store's `due` keeps for a queue's messages as well.

A pass reads the entries that are due, and no record of an instance that
sleeps but for a few it looks over, to write an entry its writer stopped
before. It runs each instance that is due under its lease (P9.97), so that
of the runners that pass together one runs an instance. `Engine::most_runs`
bounds how many of each workflow one pass runs, and the others stay due.

A start, and an instance's end, is one write of its record, its entry and
its mark where the store makes several together, and is made in an order the
next run can finish where it does not.

Each run takes the lease under a name of its own, the runner's and a
random draw, so that two runs of one runner never both hold an instance.
A runner that stopped and started again waits for its last run's lease
to lapse, and has the lapse counted.

The runner reads the instance again once it holds the lease, and renews
the lease by compare and swap, one renewal at a time for steps that run
at once:

- before each step's work;
- before each record;
- before it writes what the run came to.

A step that outlasted the lease is recorded where nobody took it over.
A runner whose lease was taken over records nothing more and leaves the
instance to the runner that took it, which does the step that was under
way again.

A run that finds a step recorded first goes on with that record. One
that stopped with the lease leaves it to lapse, and an instance whose
runners stopped three times in a row fails.

An instance that came to its end leaves a mark under its id, so that it
is not started again, and lets go of its steps. One that failed is kept
apart from the open ones, with its steps, and its id taken, until it is
forgotten.

The record of one that failed holds its input and why, in one value of the
store. So a start whose input leaves less than 512 bytes of the largest is
refused, a stop keeps 2048 characters of its words, and the reason is cut to
what the store has left.

A step whose record is more than the store holds,
or is refused, is recorded as failed for good, so that its work is not done
again. An end that is refused is written shorter: a failure without its input,
and then without its reason, and a mark without the steps it names.

A runner whose record of its own start moved on as it wrote that end
takes the mark or the failure back. One whose record is gone, let go of
by a runner that took the instance over and found that end, or is a
later start's, keeps it, as it is all that is left of the instance, and
that start finds it and lets its record go.

A runner that stopped between the two writes leaves both for the next run,
which lets the record and that start's steps go. Each start draws a name
its record and its mark keep, and its steps are kept under it, so that
letting go of one start's steps never touches another's, as an instance
forgotten and started again under its id has steps of its own.

A start writes its record before it reads whether the instance came to
its end, so that a start racing an instance's end does not run it
again. Forgetting deletes the mark first, at the stamp it read, and the
steps of its start after, so that a start made meanwhile is its own.

Before an instance's record, mark or failure goes, a note is made of the
steps that go after it, and the note goes last. A pass looks a few notes
over, and lets go of the steps a runner that stopped left behind.

A record names the version of its layout, and one of another version is
refused, by its run, by every pass and by its status, rather than read
as this one's.

`testkit`'s `FakeInstances` and `FakeJournal` stand in for a host's.

What each refusal and each stop says is a message of the crate's
catalog. The reason a store or the application gives is private in it.

## L3 `lunarlight-mailer` (Rust only)

`mailer` is a mailer a program builds once: whom its mail is from, the
domain its messages' ids are written at, and a transport. The message, its
bounds, the SMTP dialogue and each provider's request and answer are
`mail`'s.

- **Transports.** A port of one method takes a written message. Two are
  given: an SMTP server over the host's dialer, and a list of providers'
  HTTP APIs over its HTTP client, asked in turn as `mail`'s `vendors`
  says. Amazon SES's API is refused as the transport is built, since its
  requests are signed by their caller.
- **A mail.** Each address is read as one mailbox, so no text handed
  over adds a field or a recipient. A message is dated by the clock,
  known by an id of 128 random bits, and held to a megabyte as it is
  written unless the application says another.
- **From an environment.** `Ways` names what a program can send through, an
  SMTP server, a provider's API or either, over the ports it hands over, and
  `mailer` asks which of them to use, whom the mail is from and the
  credential of the program's own `Reader`, of `settings`. The program that hands over no dialer cannot be told to use a
  server.
- **Every fault at once.** A variable that is missing, or is not what it has
  to be, is named with what it has to be, all of them in one error with the
  program's other settings and none by its value. A credential is a secret of
  its variable's name. A password
  with no TLS is refused, as is one without its user name.
- **What it leaves out.** Microsoft Graph and Gmail take a token of an hour,
  which a program renews in code; Amazon SES is reached by its SMTP
  interface.
- **Notices.** A `Wording` says what each notice of a sign-in says: a
  password's work, and each change to an account. A link that verifies or resets is the application's callback with
  the token as its `token` parameter, written into the wording where
  `{link}` stands, escaped in the HTML part.
- **No wording, no notice.** A notice with no wording, of a kind the
  program does not say it has none of, a link's wording
  with a part that has no place for it, and a callback that is not
  `https`, or `http` at this machine, are each refused as the
  program starts.
- **Failures.** An error names its kind, a stage, a code and a provider,
  and never an address, a link or a server's words. It says whether the
  same mail may pass later, the wait a provider asked for, and whether
  the mail may have arrived all the same. `MailError::failure` answers it
  as `pace`'s `WorkError`.
- `testkit`'s `FakeTransport` keeps each mail it is handed.
- What each refusal says is a message of the crate's catalog, with what
  `mail` said of it, or each provider, as a message within it.

## L3 `lunarlight-webhook-sender` (Rust only)

`webhook-sender` sends an application's own webhooks. `webhook` verifies
those that come in, and signs these.

- **Written with its data.** `Webhooks::statements` writes an event for
  each subscriber the application names, in the application's transaction.
  Each waits in the table `lunarlight_queue`, in a queue of its subscriber's
  own, `webhooks-to-` and the id.
- **What is sent.** The event as the JSON of CloudEvents 1.0, in a `POST`
  signed by Standard Webhooks. `webhook-id` is the event's id, the same on
  every try and for every subscriber. An id with a full stop, which the
  signature has between its parts, is refused as it is written.
- **Two keys.** A subscriber has one key, or two while one is replaced. A
  delivery then carries both signatures in the one header.
- **Out alone.** Each request goes through `egress`. `Webhooks::new` takes
  no client whose policy lets a request inside, follows a redirect or has no
  total time. An address that is not `https` is not sent to.
- **On a host that looks names up itself.** A policy that leaves names
  unchecked is taken from a client whose resolver looks nothing up, as a
  Worker can have no other. The resolver's type says it, `NoResolver` or
  `Timed`, and any other is refused as `unchecked`. There an address
  written out is refused, and a name that leads inside is the host's network
  to refuse.
- **Each by itself.** A run asks which subscribers have a delivery due, the
  one waiting longest first, and sends to sixteen of them at once unless
  told. One subscriber's are sent one after the other. A request on Spin
  holds the component until it is answered, so there one is sent at a time,
  and a slow subscriber holds up the others for one request.
- **A run ends.** It begins nothing after twenty seconds, sends one
  subscriber a hundred at most, and ends within that time and one request.
- **One that is down.** No answer, `5xx`, `408` and `429` have the
  subscriber rest: half a minute, doubled after each failure in a row up to
  a quarter of an hour, or as long as its `Retry-After` says where that is
  longer, up to twelve hours. No delivery of its spends a try meanwhile.
- **Tried again.** An answer of `2xx` is a yes. Any other failure is tried
  again by `queue`'s `Tries`, thirteen times over about a day and a half
  unless told. `410`, and a request the policy refuses, are not.
- **Given up.** A delivery past its last try is set aside, and sent again by
  `resend` under its id.
- **Switched off.** A subscriber that answers `410`, or that fails as often
  in a row and for as long as the `Rule` says, ten times over three days, is
  sent nothing more. What waits is set aside until `switch_on`, and sent by
  `resend_all`. The application is told of both kinds, at least once.
- **A record.** `lunarlight_webhook_delivery` holds each delivery's state,
  its tries, the last status, why it failed and the first 512 characters of
  the answer, its credentials withheld: no address, no key and no event.
- **Keys.** They are read through the port `Subscribers`, which the
  application answers from where it seals them. `signing_key` draws one.
- What each refusal says is a message of the crate's catalog, with the store's
  or the application's own as an argument.
- `testkit`'s `FakeSubscribers` holds a test's, and keeps what it is told.

## L3 `lunarlight-daemon` (+ `lunarlight-daemon-std`) (Rust only)

- A program kept running by the machine it is on, for a person from their
  sign-in or for the machine from its start: a unit of systemd, an agent or
  a daemon of launchd, a task of Windows' Task Scheduler.
- **Said once.** `Daemon` holds a name, an absolute program, arguments,
  variables, a directory, an account, an output and a `Restart`, which is
  `OnFailure` unless told. A manager that has no way to do one of them has
  it refused `unsaid`: a task takes no variable, no output, no
  `Restart::Always` and no account but Windows' two service accounts.
- **Every so long.** `Daemon::every` runs the program at once and then again
  after a whole number of seconds, a minute to 31 days: by a unit and the
  timer `systemd::timer` writes, by launchd's `StartInterval`, and by a task's
  repeated trigger. A turn that comes while the last still runs is left out.
  It and a `Restart` are two answers to one question, so the last said holds.
- **Time to stop.** `Daemon::stops_within` gives the program 1 to 90 seconds
  to end before it is killed. A task has no such time and refuses it `unsaid`.
- **Written.** `systemd::unit`, `launchd::property_list` and `task::task`
  are functions that reach nothing. Each argument reaches the program as it
  is: a unit quotes it and doubles `%` and `$`, a property list escapes XML,
  and a task quotes it as Windows programs read a command line. A value with
  no spelling, such as `%PATH%` in a task, is refused `unwritable`.
- **Names** are ASCII letters, digits and `_` in parts with one `.` or `-`
  between them, so none is an option, a path or a template to a manager.
- **Whose it is.** A file's first line says who wrote it, with the SHA-256
  of the rest, as `config`'s `Marker` marks one, and a task's `Source` says
  the same. Anything else under the name is refused `foreign`: a file, a
  link, a package's unit in another directory, a job launchd read from
  another file. A file changed by hand is refused `changed` unless
  `replacing_changes` says otherwise.
- **Adopted.** `Installer::adopting` names a definition without a mark as the
  caller's, by its name and a line it holds. That one alone is replaced and
  removed as the owner's; the same name without that line stays `foreign`.
- **Installed.** The definition is made only where nothing stands, or
  written over the owner's own; the manager reads it and starts the program.
  One that is there as it is said is left running, and started where it does
  not run. One that differs is stopped, and waited for within a bound, before
  its definition is replaced, so none runs by an old one beside a file that
  says the new. Every step may be done again after a failure.
- **Asked after.** `known` answers whose the definition is and a `State`:
  whether the program runs, whether it starts again, and the status it ended
  with. What `schtasks` says is read by number alone, as its words are in
  Windows' own language.
- **Removed.** The program is stopped and its definition taken away, where
  it is the owner's.
- `Commands` is the port that runs a manager's program, and `testkit`'s
  `FakeCommands` answers for one. `daemon-std` runs `systemctl`,
  `launchctl` or `schtasks` through no shell, for two minutes at most, reads
  a mebibyte of what each writes, and finds which this machine has.
- **A task goes through no file.** `schtasks` takes one from a file alone,
  and whoever changes that file before it is read decides what the machine
  runs. So Windows' own shell is handed the task on its input, by a command
  that uses no module, with an environment that names no library.
- What each refusal says is a message of either crate's catalog. A path and the
  system's words are private in it.
- Vectors under `vectors/daemon/`, fuzz target `daemon_write`. Task
  Scheduler takes, runs and gives up a real task in CI's `windows` job;
  systemd and launchd do so in `daemon-std`'s `tests/live.rs` where a person
  asks for it. That a program comes back with a machine or a sign-in takes
  one.

## L3 `lunarlight-claim` (+ `lunarlight-claim-std`) (Rust only)

- A lock between processes, kept in files through `files`' port. `lock` is
  the one inside a process, and `store`'s `Lease` the one between processes
  that share a store.
- **One file for each holder.** A claim has a directory of its own, and each
  time it is taken a file named by a number one higher is made, only where
  nothing stands. Of the holders that try at once one has it, and no file is
  written by two of them, so nothing asks a file system for a write that
  compares first. A name that is no number is not looked at.
- **What the file says.** `Record` is text of six lines: `lunarlight-claim
  1`, `state`, `beat`, `lifetime-ms`, `presence` and `holder`. It is read
  within 1024 bytes, to the byte as it is written. Any other file at a
  number is refused `foreign`, and neither written nor removed. What
  is left of a claim's file is not foreign: nothing, or its beginning, with
  the NULs a disk fills a file with after it.
- **Somebody unknown.** What is left of a claim's file, at the highest number,
  is held: `Taken::Unread` says under which number, and `standing` answers
  that with no record. No look, wait, lifetime or `seize` gets past it, only
  `seize_unread` with its number, for a person who says that nobody is at it.
  Below a higher number it is nobody's, and is cleared away.
- **Who is gone.** The host is asked first, through `Presence`: a holder
  that lives keeps its claim however silent it is, and one that is gone
  loses it at once. Where the host cannot say, `Watch` judges by silence: a
  claim a waiter saw unchanged for the whole lifetime written in it is over.
- **No clock.** A waiter counts the time it slept and nothing else, so a
  clock set back or forward changes nothing. A waiter whose machine slept
  reads the claim again before it judges, and finds it renewed.
- **Two that overlap.** A holder writes and then looks; whoever takes over
  makes its file and then looks. At least one sees the other. A new holder
  that finds the old one renewed takes its file away and answers `Lost`. A
  holder that finds itself overtaken as it renews leaves its file as `free`,
  so the numbers go on where both give way.
- **Waiting.** `take` looks once and waits for nothing, so it never judges
  by silence. `wait` looks every quarter of the lifetime, a second at most
  unless the caller says otherwise, within its bound. Who waited longest
  does not go first.
- **Keeping it.** `renew` counts the beat up and answers whether the claim
  is held still. `during` does so before a piece of work and three times in a
  lifetime beside it, drops the work where the claim is lost, and stops
  after two renewals in a row that fail. The timer counts a lifetime from
  each renewal, and the work ends with it as `late` where none is heard, a
  write that never answers and one that holds the thread among them.
- **Taken from the living.** `seize` takes a claim from a holder that lives,
  for a person who says so, and only under the `Fence` they saw it held by:
  where another holds it since, it answers `Busy`. The holder finds out as it
  renews, looks or lets go, and `during` drops its work.
- **Letting go.** `release` takes the `Held` only the holder has, and leaves
  its file as `free`, which keeps the number. A `Held` that is dropped is
  gone without a word.
- **The fence.** `Held::fence` is the file's number. A holder whose machine
  slept past its lifetime writes before it looks, and only what it writes to
  can refuse it: `Fence::follows` is that rule.
- `claim-std`'s `StdPresence` ties a presence to a lock on a file of its own, which
  the system lets go of as the process ends. A process id is never asked
  after, since the system hands it out again. A mark holds the machine's
  name, and one of another machine, one that is not there and one on a file
  system whose locks hold nobody off are unknown.
- On a network disk the claim is as good as the step that makes a file only
  where none is. On NFS under Linux `files-std` makes it by a hard link, which
  the server decides, and sees by the file itself whether a link whose answer
  was lost was made. Where a file system has neither that rename nor hard
  links, as exFAT on a Mac, a claim is refused as unsupported: its name is
  taken by an empty file first, and a crash then would hold everybody off.
- `Claim::reserving` takes that file for a reserved number, by the caller's
  choice. Every claimant reads it as held, with the choice or without, so the
  two never both hold. One who was let past finds a maker that was slow and
  not gone give way, as its number is the lower. A renewal and a release are
  a rename over the file, which exFAT and FAT32 both have.
- What each refusal says is a message of the crate's catalog. A file's path
  and a host's words are private in it.
- Vectors under `vectors/claim/`, fuzz target `claim_read`. `testkit`'s
  `FakePresence` stands in for a host. `claim-std` runs processes against
  each other on Linux and on Windows, and kills one that holds the claim.
  `disks.sh` runs claims on images of exFAT and FAT32 on macOS.
