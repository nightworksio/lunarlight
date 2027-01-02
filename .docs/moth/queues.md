# Queues

A queue has work done later: a webhook answered at once and acted on
after, a mail sent, a page fetched again. It carries one type of message,
and its handler says whether the work was done.

[`lunarlight-queue`](../../crates/lunarlight-queue/README.md) is the queue,
and works without Moth.
[`lunarlight-moth-queue`](../../crates/lunarlight-moth-queue/README.md)
adds its consumers to an application.

| Host | The queue it gives |
|---|---|
| a native process, Spin | `SqlQueue`, a table in the SQL database |
| Cloudflare Workers | Workers Queues |
| AWS Lambda | SQS |
| Fastly Compute | none: `KvQueue`, polled beside its requests |
| any, with no database | `KvQueue`, in a key-value store |
| a native process with no store | `MemoryQueue`, which a stop empties |

## A message

A message is a type of yours, written and read back as JSON through
`lunarlight-json`. `Unfit` says why a value read is no such message:

<!-- from: crates/lunarlight-queue/src/message.rs -->

```rust
use lunarlight_json::{New, Node, Step};
use lunarlight_queue::{Message, Unfit};

/// A page to fetch again.
struct Refetch {
    url: String,
}

impl Message for Refetch {
    fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
        write(&New::Object(vec![("url", New::String(&self.url))]))
    }

    fn read(node: Node<'_>) -> Result<Self, Unfit> {
        let url = node.get(Step::Key("url")).and_then(|url| url.as_str());
        let url = url.ok_or_else(|| Unfit::new("it has no url"))?;
        Ok(Self { url: url.to_owned() })
    }
}
```

## What it says of itself

A queue carries each message as an event of
[CloudEvents 1.0](https://github.com/cloudevents/spec/tree/v1.0.2), on every
host, so that a consumer in any language reads it. You name where its
messages are from and what they are, once for each queue:

<!-- from: crates/lunarlight-queue/src/event.rs -->

```rust
let placed = Envelope::new("https://shop.example/orders", "example.shop.order.placed")?;
assert_eq!(placed.source(), "https://shop.example/orders");
assert!(placed.takes("example.shop.order.placed"));
assert!(!placed.takes("example.shop.order.sent"));
```

A consumer takes events of that type from any system that writes to its
queue. One of another type is tried again as `Tries` says, and set aside as
`unknown` after its last try. `Envelope::also` adds a type it takes.

### Changing a message

While a version is rolled out, a consumer of the one before is handed what
the new one sends. So deploy first the reader, then the sender:

1. Deploy a consumer that reads the old message and the new one.
2. Once every copy runs it, deploy what sends the new one.
3. Read the old one until no message of it waits, set aside ones included.

Give a message an older consumer cannot read a type of its own, which the
first deployment takes with `Envelope::also`. An older consumer then leaves it
for a later one, for as long as its tries last: seven and a half minutes at
most as `STANDARD_TRIES` has it. The later one has the tries that are left. A
message of a type it takes and cannot read is set aside at once.

A message set aside so is kept whole, with its type in the reason. Try it again
once a consumer takes the type.

The event costs 59 bytes beside its id, source and type, and 72 more with a
trace, out of the 128 kB Workers Queues carry or SQS's mebibyte.

## A consumer

A `Consumer` is a queue and its handler, an async closure over a
`Received` message. `app.queue(consumer)` adds it, and the host delivers
to it:

<!-- from: crates/lunarlight-moth-queue/src/app.rs -->

```rust
let mail = QueueName::new("mail")?;
let send = |_: Received<Refetch>| async { Ok::<(), WorkError>(()) };
let refetch = Envelope::new("https://notes.example/pages", "example.notes.page.refetch")?;
let queue = Queue::new(mail.clone(), refetch);
let app = App::new(()).queue(Consumer::new(queue, send, Undrawn))?;
let queues = app.queues().ok_or("the application consumes its queue")?;
assert_eq!(queues.names().collect::<Vec<_>>(), [&mail]);
```

A handler answers how its try went with a `WorkError`:

| It answers | What happens |
|---|---|
| `Ok(())` | the message is done |
| `WorkError::again(error)` | tried again after a doubling wait, spread at random |
| `WorkError::after(why, wait)` | tried again after that wait, as a `Retry-After` says |
| `WorkError::never(why)` | set aside at once, with its reason |

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
move |received: Received<Word>| {
    let db = Arc::clone(&db);
    async move {
        let attempt = received.attempt();
        let word = received.into_message().0;
        match word.as_str() {
            "never" => return Err(WorkError::never("gone")),
            "again" if attempt == 1 => {
                return Err(WorkError::after("busy", Duration::from_secs(3)));
            }
            _ => {}
        }
        kept_said(&db, format!("{word}:{attempt}"))
            .await
            .map_err(WorkError::again)
    }
}
```

`Tries` says how many tries a message has in all; after the last it is
set aside, whatever it came to, and keeps its reason.

## Sending

A handler sends through the `Sender` port its host gives. `Queue::outgoing`
makes a message with an id, and `after` holds it back:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
let id = MessageId::new(&word).map_err(|_| StatusCode::BAD_REQUEST)?;
let queue = work().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
let outgoing = queue.outgoing(id, &Word(word.clone()));
```

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
notes
    .queues
    .send(queue.name(), vec![outgoing])
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
Ok(StatusCode::ACCEPTED)
```

`outgoing.traced(trace.context())` has the message carry the trace of the
request that sent it, `trace` being the
[`Trace`](../../crates/lunarlight-moth-otel/README.md) a handler takes. Its
consumer reads it with `received.trace()`, and begins its span with that as
the parent.

## One event, several receivers

Where several parts of your application act on one event, list them in one
`Receivers`. Each has the event in a queue of its own, so one that fails is
tried again alone and holds up no other:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
Ok(Receivers::new(envelope)
    .with(mailing, tries, receiving("mailing", false), Undrawn)?
    .with(counting, tries, receiving("counting", true), Undrawn)?)
```

`app.receivers(receivers)` consumes each of them, and `receivers.topic()`,
kept in your context, sends the event to all:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
let event = notes.paid.outgoing(id, &Word(word)).map_err(|_| failed)?;
let sent = notes.paid.send(&notes.queues, &event).await;
```

A receiver you add later gets the events sent from then on, and none from
before. With the data it belongs to, an event is `topic.sent(&table, &event)`
or `topic.written(&outbox, about, &event)`, a statement for each receiver.

## A message sent with its data

An order that is saved and a message about it are kept together or not at
all where the message is one more statement of the order's transaction.
Where the queue is a table of the same database, on a native process and on
Spin, `queue.statement` is that statement. On Cloudflare Workers the `Outbox`
of `lunarlight-queue`, a table in D1, keeps the message, and a job sends it
on to Workers Queues:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
let sent = notes.outbox.statement(queue.name(), &word, &outgoing);
let kept = Statement::change(
    "INSERT INTO placed (word) VALUES (?1)",
    vec![Value::Text(word)],
);
let both = notes.db.transaction(vec![kept, sent]).await;
```

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
/// The job that sends the words of the outbox, a hundred at most.
async fn relay(notes: Arc<Notes>, _: Fired) -> Result<(), StoreError> {
    notes.outbox.run(&notes.queues, 10).await.map(drop)
}
```

You list that job yourself, with `app.schedule`. Messages about one thing,
which the second argument names, are sent in the order they were written.
AWS Lambda takes an `Outbox` over a SQL database you bring; its own store
has none.

It is not the `Outbox` a handler takes for
[a sign-in's notices](sign-in.md#what-a-person-is-sent), a list in memory of
what is sent once the request is answered.

With [`lunarlight-sql`](sql.md), the statement is a `Bound` among those of
`Database::together`, by `.into()`.

## A queue without a database

A queue the program keeps itself is a `Backlog`, which its host polls.
`KvQueue` keeps one in any store of the kit's `Kv` port, with the claims,
tries, waits and messages set aside of `SqlQueue`:

<!-- from: crates/lunarlight-queue/src/kept.rs -->

```rust
let minute = Duration::from_secs(60);
assert!(KvQueue::new(FakeKv::default(), StoppedClock::default(), minute).is_ok());

// A store whose host does not promise a single winner is refused, unless the
// program says that its handlers may do one message's work twice at once.
let unproven = KvQueue::new(FakeKv::unproven(), StoppedClock::default(), minute);
assert_eq!(unproven.err().map(|refused| refused.kind()), Some("unproven"));
let shared = KvQueue::shared(FakeKv::unproven(), StoppedClock::default(), minute)?;
assert!(!shared.is_one_consumer_s());
```

A store whose reads may be old, such as Fastly's, does not compile there: a
message that is done could be handed over again. `KvQueue::shared` takes it.

Each poll reads the entries of the messages that are due and the messages it
claims, however many wait or are set aside: a message that waits has an
entry by the instant it is due.

`KvQueue::in_memory` keeps one in the process's memory, for work that may be
lost. **A stop loses every message it holds.** The host says so as it starts,
and a host whose events may each reach another process refuses it.

Each queue's keys begin with its name, so DynamoDB, which makes a key's first
part its partition, keeps each queue in a partition of its own.
`KvQueue::names` reads the name of every queue it was sent to.

A message that is done leaves a mark, so that one sent again is known: for a
day in a store, for an hour in memory, or as long as `remembering` says. The
queue lets go of older ones itself, some with each batch it hands over.
`Backlog::forget` lets go of all of them at once. `SqlQueue` does the same
with the rows of what is done, after a day.

| Host | How it is polled |
|---|---|
| a native process | `Server::queue(queue, pause)`, from a timer |
| Spin | `Host::kv_queue(label)`, at each tick |
| Cloudflare Workers | `Worker::polling(queue, rounds)`, at each firing of the cron trigger |
| Fastly Compute | `Service::polling(app, queue)`, a batch after each answer |

Fastly has no timer, so a message there waits for the next request. Its KV
store promises neither one winner nor current reads, so its queue is a
`KvQueue::shared`.

## What was set aside

A message set aside waits for you with its reason. Say where they are, and
`moth-cli`'s [`letters` commands](commands.md) list them, try them again and
let one go:

<!-- from: crates/lunarlight-moth-queue/src/app.rs -->

```rust
let letters = Letters::new().queue(Arc::new(table), [mail]);
let app = App::new(()).keep_letters(letters);
```

## At least once

A message may arrive twice: a host whose consumer stopped half way
delivers it again. `Once` keeps a mark in the store for each message that
was done, so its work is done once. Its id is the same on every try.

An upgrade that brings a migration of the queue's table, as the one that adds
its column `claims`, is rolled out with the old consumers stopped first. One
that runs on beside the new counts no claim of its own, so what came of a
message could be written twice.

Nothing prints a message: a delivery's `Debug` shows its length, and a
reason a handler gives has every credential withheld before it is kept.

The specification is [l3-work.md](../spec/l3-work.md), and what each host
gives is in [moth.md](../spec/moth.md#queues).
