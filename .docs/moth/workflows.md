# Workflows

A workflow is work in steps that survives a restart: an order charged, its
goods reserved, its receipt sent an hour later. What a step answered is
recorded before the next runs, so a restart does not charge twice.

[`lunarlight-workflow`](../../crates/lunarlight-workflow/README.md) runs
one, and works without Moth.
[`lunarlight-moth-workflow`](../../crates/lunarlight-moth-workflow/README.md)
keeps an application's for its host.

| Host | How it runs a workflow |
|---|---|
| Cloudflare Workers | Cloudflare's Workflows record each step |
| a native process, Spin, AWS Lambda | `Engine`, over the host's key-value store, run from a scheduled job |
| Fastly Compute | none: it has no scheduled job to run one from |

## A workflow

A body is an async closure of the `Steps` and its input. Each step has a
name, is tried as `Tries` says, and answers a value that is recorded.
`steps.sleep` waits, and a restart waits only what is left:

<!-- from: crates/lunarlight-moth-workflow/src/app.rs -->

```rust
/// An order: charged, and its receipt sent a minute later.
let orders: Flow<String> = Flow::new(WorkflowName::new("orders")?);
let body = |steps: Steps, order: String| async move {
    let charge = move |_: Attempt| {
        let order = order.clone();
        async move { Ok::<String, WorkError>(format!("charged {order}")) }
    };
    let receipt: String = steps.run("charge", STANDARD_TRIES, charge).await?;
    steps.sleep("cool off", Duration::from_secs(60)).await?;
    let send = move |_: Attempt| {
        let receipt = receipt.clone();
        async move { Ok::<String, WorkError>(receipt) }
    };
    steps.run("send the receipt", STANDARD_TRIES, send).await?;
    Ok::<(), StopError>(())
};
let workflows = Workflows::new().with(Workflow::new(orders, body))?;
let (kv, clock, random) = (FakeKv::default(), StoppedClock::default(), FakeRandom::seeded(1));
let engine = Engine::new(kv, clock, random, "one", LIFETIME)?;
let app = App::new(()).run_workflows(workflows, engine, utc("* * * * *")?)?;
assert_eq!(app.jobs().map(|(name, _)| name).collect::<Vec<_>>(), ["workflows"]);
assert!(app.workflows().is_some());
```

`run_workflows` adds the job that runs them over an `Engine`. On Workers,
`keep_workflows` hands them to Cloudflare's Workflows instead, and any
other host refuses to start an application that leaves them to it.

## Starting one, and where it stands

A `Flow` starts an instance under an id of yours, once: a second start
under the same id answers `Started::Already`. `status` says where it
stands:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
let id = instance(&id)?;
let started = notes.orders.start(&notes.flows, &id, &word).await;
match started.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)? {
    Started::Created => Ok(StatusCode::CREATED),
    Started::Already => Ok(StatusCode::OK),
}
```

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
let status = notes.orders.status(&notes.flows, &id).await;
let status = status.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
match status.ok_or(StatusCode::NOT_FOUND)? {
    Status::Failed(why) => Ok(format!("failed: {why}")),
    status => Ok(status.name().to_owned()),
}
```

## Rules a body keeps

- **Do everything through steps**, and ask for them in the same order on
  every run. A run after a restart calls the body again from the start;
  each recorded step answers its value and does no work.
- **Hand each stop on**, as `?` does. A step that sleeps, or that no version
  reads yet, stops the run and has not failed. No step begins after it, and the
  instance does not end in that run, whatever the body answers.
- **A step's failure is the body's to answer**, with a refund say. One that is to
  be tried again is, before the instance fails.
- **Steps of several names may be asked for at once.** Over a store a run ends
  once every branch waits, and the next is due at the earliest instant. On
  Cloudflare no step stops another, and each branch goes on by itself.
- **A failure waits for the work beside it**, which is recorded, and for no
  sleep. A body that returns gives its sleeping branches up.
- **A step's work asks for no step.** One asked for there fails, naming both.
- **A step's work runs at least once.** A runner that stops after the
  work and before its record does it again, so key work that must not
  happen twice by `Attempt::key`, as an `Idempotency-Key`.
- **A failure says what comes next**, as a queue's does:
  `WorkError::again`, `WorkError::after` with a wait, or `WorkError::never`.
  A step that fails for good fails its instance, which keeps why.

Nothing prints an input or a step's value: the `Debug` of a workflow and
its steps shows their names alone.

## Deploying a new version

An instance outlives the version that started it, and while a version is
rolled out, a copy of the one before may run what the new one started.

A run that cannot read an input or a step's value leaves the instance open and
comes back to it, a minute after, then two, and so on up to six hours, or as
`Workflows::unread` says. No pass is the last, and the instance never fails for
it. The log has a line at each, with the instance and the pass.

No recorded step is done again meanwhile: one that charged has its record, and
keeps its key. Once a version has read the instance, the waits start from a
minute again.

So the way on is to deploy a version that reads it. To end an instance instead,
deploy one that reads it, or has its workflow, and answers `StopError::failed`.

On Cloudflare an instance of a workflow the running version has not waits so
too. Elsewhere it waits until a version that has it runs. The log says once an
hour how many are due, of which workflows, and which this application has:
another one over the same store may have the rest.

An instance that failed, by its body or a step that failed for good, keeps its
record. `Engine::forget` lets it go, and a start after it does every step again
under other keys, so what was charged is charged again. On Cloudflare the
platform's `restart` from a step keeps what the steps before it recorded, and
does that step and those after it again.

No run is told that a body changed. A recorded step the body does not ask for
is passed over, and a renamed one does its work again, under another key. Except
on Cloudflare, the log names such steps once the instance came to its end, and
`Engine::unasked` answers them.

- **First the reader, then the writer.** Deploy the code that reads a new
  input or value, and only then the code that writes it. Read the old one
  for as long as an instance that holds it is open.
- **First the workflow, then what starts it**, in two deployments.
- **Keep a step's name, order and meaning** while an instance that recorded
  it is open. A body that changes more is a workflow of another name,
  beside the old one until its instances have ended.

Cloudflare does not document which version of a Worker runs an instance
while one is rolled out, so the rules are the same there. It says that a run
may be let go of in a sleep and called again after, and does not promise it: in
the tests' workerd a run stays in memory over a sleep of seconds. One that does
is of its old version until it ends, and waits.

The specification is [l3-work.md](../spec/l3-work.md), and how each host
runs one is in [moth.md](../spec/moth.md#workflows).
