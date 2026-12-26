# Work in the background

Work that outlives the request that asked for it: done later, tried again
where it failed in a way that may pass, and kept with its reason where it
never will. Each component runs over ports, a store, a clock and random
bytes, and starts no task of its own.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`queue`](#queue) | messages of a type of yours, tried again and set aside | yes | | |
| [`workflow`](#workflow) | work in steps, each recorded before the next | yes | | |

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
        async move { Ok::<String, Failure>(format!("charged {order}")) }
    };
    steps.run("charge", Tries::STANDARD, charge).await?;
    Ok::<(), Stop>(())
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
