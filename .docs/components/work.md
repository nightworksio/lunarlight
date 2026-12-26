# Work in the background

Work that outlives the request that asked for it: done later, tried again
where it failed in a way that may pass, and kept with its reason where it
never will. Each component runs over ports, a store, a clock and random
bytes, and starts no task of its own.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`queue`](#queue) | messages of a type of yours, tried again and set aside | yes | | |

[Moth](../moth/README.md) joins each to an application, and each works
without it.

## `queue`

A message is a type of yours, written as JSON. A `Consumer` is a queue and
its handler, and `Queues` hands each delivery to the consumer of its
queue:

<!-- from: crates/lunarlight-queue/src/lib.rs -->

```rust
let pages = QueueName::new("pages")?;
let fetch = |received: Received<Refetch>| async move {
    match received.into_message().url.as_str() {
        "" => Err(Failure::never("it names no page")),
        _ => Ok(()),
    }
};
let queues = Queues::new().with(Consumer::new(Queue::new(pages.clone()), fetch, Undrawn))?;
let delivery = Delivery::new(MessageId::new("p-1")?, r#"{"url":"/notes"}"#, 1);
assert_eq!(answered(queues.deliver(&pages, delivery))?, Ok(Verdict::Done));
```

A handler answers a `Failure` where its work was not done: `again`,
`after` a wait it names, or `never`. `Tries` says how many tries a message
has and how long it waits between two.

`SqlQueue` keeps a queue in one table of any `Sql`, each message claimed
for a while so that two consumers never take one. Over another queue,
`Sender` is the port to write, and `Once` keeps a mark in any `Kv` so that
a message delivered twice is done once.

A message is never printed: a delivery's `Debug` shows its length. See
Moth's [queues page](../moth/queues.md), the
[crate README](../../crates/lunarlight-queue/README.md) and
[the spec](../spec/l3-work.md).
