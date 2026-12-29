# lunarlight-stop-tokio

Layer 3, edges, host: done once the process is told to stop, by a signal,
on tokio.

A program that serves goes on until somebody tells it to stop: a
container's orchestrator or a service manager by `SIGTERM`, a person at a
terminal by ctrl-c, which is `SIGINT`. On Windows these are ctrl-c and
ctrl-break, a console that is closed and a system that shuts down. Where
nobody listens, the operating system ends it there and then, with a
request half answered.

`signalled` listens for each and answers a future, which whoever serves
waits for beside its work, and then lets that work finish.

```rust
use lunarlight_stop_tokio::signalled;

let stop = signalled()?;
// Bind the address or read the input here: a signal is heard already.
stop.await;
```

The signals are the whole process's: from the first call on, neither ends
the process by itself, whether the future is still there or not, as tokio
has it. So a program that has stopped serving returns from its `main`.

It is a host crate: it reaches the operating system's signals, so no core
crate names it, and nothing of it is of use on a wasm32 target.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
