---
goal: Work in the background
---

# Work in the background

Work that outlives the request that asked for it: done later, tried again
where it failed in a way that may pass, and kept with its reason where it
never will. Each component runs over ports, a store, a clock and random
bytes, and starts no task of its own.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`queue`](#queue) | messages of a type of yours, tried again and set aside | yes | | |
| [`ledger`](#ledger) | a scheduled job run once, however many processes find it due | yes | | |
| [`workflow`](#workflow) | work in steps, each recorded before the next | yes | | |
| [`mailer`](#mailer) | mail over an SMTP server or a provider's API | yes | | |
| [`signin`](#signin) | who a request is from: sessions and every sign-in | yes | | |
| [`signin-mailer`](#signin-mailer) | the notices of a sign-in, sent as mail | yes | | |
| [`webhook-sender`](#webhook-sender) | the webhooks you send, each subscriber's by itself | yes | | |
| [`daemon`](#daemon) | a program kept running by systemd, launchd or Task Scheduler | yes | | |
| [`stop-tokio`](#stop-tokio) | done once the process is told to stop | yes | | |
| [`apart`](#apart) | a future run by its own request in an isolate of Workers | yes | | |

[Moth](../moth/README.md) joins each to an application, and each works
without it.

## `queue`

A message is a type of yours, written as JSON. A `Consumer` is a queue and
its handler, and `Queues` hands each delivery to the consumer of its
queue:

<!-- from: crates/lunarlight-queue/src/lib.rs -->

```rust
let refetch = Envelope::new("https://notes.example/pages", "example.notes.page.refetch")?;
let pages = Queue::new(QueueName::new("pages")?, refetch);
let fetch = |received: Received<Refetch>| async move {
    match received.into_message().url.as_str() {
        "" => Err(WorkError::never("it names no page")),
        _ => Ok(()),
    }
};
let queues = Queues::new().with(Consumer::new(pages.clone(), fetch, Undrawn))?;
```

A queue carries each message as an event of CloudEvents 1.0, whose source
and type its `Envelope` names, so another system reads it or writes one.

A handler answers a `WorkError` where its work was not done: `again`,
`after` a wait it names, or `never`. `Tries` says how many tries a message
has and how long it waits between two.

`SqlQueue` keeps a queue in one table of any `Sql`, each message claimed
for a while so that two consumers never take one. Over another queue,
`Sender` is the port to write, and `Once` keeps a mark in any `Kv` so that
a message delivered twice is done once.

`KvQueue` keeps one in a key-value store and `MemoryQueue` in the process's
memory, which a stop empties: both keep what `SqlQueue` promises, and a host
polls each as a `Backlog`.

A message is never printed: a delivery's `Debug` shows its length. See
Moth's [queues page](../moth/queues.md), the
[crate README](../../crates/lunarlight-queue/README.md) and
[the spec](../spec/l3-work.md).

## `ledger`

Several processes, or each instance of a platform's cron, find the same
job due. The ledger keeps in a table of any `Sql` the instant each job was
read up to, and the one that moves it on runs the job:

<!-- from: crates/lunarlight-ledger/src/tests.rs -->

```rust
let (one, other) = (ledger.read().await.unwrap(), ledger.read().await.unwrap());
let first = ledger.take(&one, "sweep", &when, at(70)).await.unwrap();
let second = ledger.take(&other, "sweep", &when, at(71)).await.unwrap();
assert_eq!((first, second), (Taken::Run(at(60)), Taken::Elsewhere));
```

- A job that fell behind runs once, for the last instant it missed.
- A job the table does not know is met, and runs from its next instant on.
- An instant from a clock that is ahead is not due until now reaches it.
- A job of a moment its program names runs once that came, by `take_moment`.
- A job woken at an instant, by `wake`, runs once that came, by `take_wake`.

Moth's native and Spin hosts run their jobs by it. See the
[crate README](../../crates/lunarlight-ledger/README.md) and
[the spec](../spec/l3-work.md).

## `workflow`

A body does its work through its `Steps`. What a step answered is recorded
before the next is asked for, so a run after a restart goes on at the
first step that was not:

<!-- from: crates/lunarlight-workflow/src/lib.rs -->

```rust
let orders: Flow<String> = Flow::new(WorkflowName::new("orders")?);
let body = |steps: Steps, order: String| async move {
    let charge = move |_: Attempt| {
        let order = order.clone();
        async move { Ok::<String, WorkError>(format!("charged {order}")) }
    };
    steps.run("charge", STANDARD_TRIES, charge).await?;
    Ok::<(), StopError>(())
};
let workflows = Workflows::new().with(Workflow::new(orders.clone(), body))?;
```

An `Engine` runs them over any `Kv`, each instance under a lease, so the
copies of a program share the work. `run_due` is one pass, called from
whatever wakes the program:

<!-- from: crates/lunarlight-workflow/src/lib.rs -->

```rust
let engine = Engine::new(kv, clock, random, "one", LIFETIME)?;

let id = InstanceId::new("o-1")?;
let started = answered(orders.start(&engine, &id, &"milk".to_owned()))??;
assert_eq!(started, Started::Created);
answered(engine.run_due(&workflows))??;
assert_eq!(answered(orders.status(&engine, &id))??, Some(Status::Done));
```

A step's work is done at least once: key what must not happen twice by
`Attempt::key`. A platform with workflows of its own is reached by an
`Instances` and a `Journal` of its own. See Moth's
[workflows page](../moth/workflows.md), the
[crate README](../../crates/lunarlight-workflow/README.md) and
[the spec](../spec/l3-work.md).

## `mailer`

One `Mailer` is built as a program starts: whom its mail is from, the
domain its ids are written at, and a `Transport`, an SMTP server through
`Smtp` or providers' APIs through `Apis`:

<!-- from: crates/lunarlight-mailer/src/lib.rs -->

```rust
let api = Api::postmark(Secret::named("POSTMARK_TOKEN", "server-token".to_owned()))?;
let mailer = Mailer::new(
    Mailbox::parse("Notes <hello@notes.example>")?,
    "notes.example",
    Apis::new(vec![api], &http)?,
    StoppedClock::default(),
    FakeRandom::seeded(7),
)?;

let mail = Mail::new("ada@example.test", "Your export is ready", "It waits for you.")?;
let carried = answered(mailer.send(mail))??;
```

`MailError::failure` answers a mail that was not sent as a queue's handler
and a workflow's step answer a try. An error names a stage, a code and a
provider, and never an address or a link.

Moth's [mail page](../moth/mail.md) shows each transport and the wording
of a notice. See the
[crate README](../../crates/lunarlight-mailer/README.md) and
[the spec](../spec/l3-work.md).

## `signin`

Who a request is from. It reads the `http` crate's headers and answers with
cookies, and keeps a session, a link and a sign-in under way in your
store:

<!-- from: crates/lunarlight-signin/src/lib.rs -->

```rust
// Whoever is about to sign in is named before anything of them is judged.
let proving = answered(sessions.proving(&kv, "account-7"))??;

// Once it held they have a session begun, and the answer sets its cookie.
let (nobody, proven) = (HeaderMap::new(), proving.held());
let started = answered(sessions.start(&kv, &random, &clock, &nobody, &proven))??;
let mut response = Response::new(());
started.set(&mut response)?;

// The browser's next request carries it back.
let cookie = started.cookie();
let pair = format!("{}={}", cookie.name(), cookie.value().expose());
let mut headers = HeaderMap::new();
headers.insert("cookie", HeaderValue::from_str(&pair)?);
let session = answered(sessions.load(&kv, &clock, &headers))??;
assert_eq!(session.ok_or("a session is kept")?.subject(), "account-7");
```

`Passwords`, `MagicLinks`, `Provider` and `Passkeys` each end in a session
begun so, and `SecondFactor` stands between a first factor and the session
where an account has a second. What a password reset ends is every session,
bearer token, link and access key of its account. Turn the default features
off to leave `password`, `oauth`, `passkey` or `access-key` out.

Moth's [sign-in](../moth/sign-in.md) and [auth](../moth/auth.md) pages show
each of them in an application.
See the [crate README](../../crates/lunarlight-signin/README.md) and
[the spec](../spec/l3-signin.md).

## `signin-mailer`

A `Notifier` is the `Notices` that `signin` hands what a person is sent,
over a `Mailer`. You say once what each notice says, in a `Wording`, and
hand it to `signin`'s `Outbox`, which sends once the answer is. See
Moth's [mail page](../moth/mail.md#the-notices-of-sign-in), the
[crate README](../../crates/lunarlight-signin-mailer/README.md) and
[the spec](../spec/l3-signin.md).

## `webhook-sender`

`Webhooks` sends an event to each subscriber you name: signed by Standard
Webhooks, over `https`, and never to an address inside your network. You
write it in the transaction that saves the data it tells of, and a job sends
it.

<!-- from: crates/lunarlight-webhook-sender/src/lib.rs -->

```rust
use lunarlight_egress::{Egress, Policy};
use lunarlight_queue::{Envelope, MessageId};
use lunarlight_rand::Undrawn;
use lunarlight_secret::Secret;
use lunarlight_store::Dialect;
use lunarlight_testkit::{
    StoppedClock, FakeResolver, FakeSubscribers, ScriptedHttp, ScriptedSql,
};
use lunarlight_webhook_sender::{Subscriber, SubscriberId, Webhooks};

// Who is sent them, which an application reads from its own database.
let billing = SubscriberId::new("billing")?;
let subscriber = Subscriber::new("https://billing.example/hooks", Secret::new("whsec_AAAA"));
let subscribers = FakeSubscribers::default().with(billing.clone(), subscriber);

// The client and the database of its host. Here `lunarlight-testkit`'s
// fakes stand in for them, so nothing is sent.
let http = ScriptedHttp::default();
let client = Egress::new(&http, FakeResolver::default(), Policy::STANDARD);
let sql = ScriptedSql::new(Dialect::Postgres);
let webhooks = Webhooks::new(&subscribers, client, &sql, StoppedClock::default(), Undrawn)?;

// An event, written in the transaction that saves the order it tells of.
let placed = Envelope::new("https://shop.example/orders", "example.shop.order.placed")?;
let event = placed.outgoing(MessageId::new("order-7-placed")?, &Placed)?;
assert_eq!(webhooks.statements([&billing], &event)?.len(), 1);
```

A subscriber that is slow or down holds up no other. Each delivery is tried
again after a growing wait and leaves a record; a subscriber that keeps
failing is switched off, and you are told.

Your subscribers and their keys stay in your own store, behind the port
`Subscribers`. While you replace a key, both are valid. See the
[crate README](../../crates/lunarlight-webhook-sender/README.md) and
[the spec](../spec/l3-work.md).

## `daemon`

A tool that works beside its user is started with it and started again when
it fails. You say what is to run once, and it is written for the manager the
machine has:

<!-- from: crates/lunarlight-daemon/src/lib.rs -->

```rust
let owner = Name::new("acme")?;
let agent = Daemon::new(Name::new("nl.acme.agent")?, "/opt/acme/bin/agent")
    .described("Acme's agent")
    .arguments(["serve", "--title", "100% yours"]);

let unit = systemd::unit(&agent, &owner, Scope::User)?;
```

[`daemon-std`](../../crates/lunarlight-daemon-std/README.md)'s `installer`
finds the manager of this machine and installs the program, says whether it
runs, and removes it again.

Each definition carries your mark. A file, a unit of a package or a task
that does not is left as it is, and so is one of yours that somebody changed
by hand, unless you say otherwise.

A definition you wrote before you used this crate has no mark.
`Installer::adopting` names it as yours, by its name and a line it holds.

`Daemon::every` runs a program that ends every so long, and
`Daemon::stops_within` says how long it may take to stop.

That a program comes back after a restart, with the machine or at the next
sign-in, is not proven: the definition asks for it, and no test restarts a
machine. Try it on yours before you rely on it. CI has Windows alone
install, ask after and remove a real program. For systemd and launchd a
person runs the same test, with `LUNARLIGHT_DAEMON_LIVE` set.

What a manager cannot do is refused and not left out: Task Scheduler sets no
variable and keeps no output. Put no credential in a definition, as others
may read it. See the [crate README](../../crates/lunarlight-daemon/README.md),
[the spec](../spec/l3-work.md) and
[`vectors/daemon`](../../vectors/daemon).

## `stop-tokio`

`signalled` listens for `SIGTERM` and ctrl-c from the moment you call it, and
answers a future that is done once either comes. Wait for it beside your work
on tokio, and then let that work finish. See the
[crate README](../../crates/lunarlight-stop-tokio/README.md) and
[the spec](../spec/l3.md).

## `apart`

In Cloudflare Workers, a request that waits for another is cancelled as code
that hangs, and one that is cut never lets go of what it held. Where your
Worker shares a `Lock`, an `AtOnce`, a `Cache` or a `ProviderKeys` between its
requests, hand `apart` the whole work of each event, and `apart_in_object` that
of each call of a Durable Object.

Moth's hosts do so themselves. See the
[crate README](../../crates/lunarlight-apart/README.md) and
[the spec](../spec/l3.md).
