# lunarlight-port

Layer 0, base: the plumbing every port of Lunarlight has, written once.

A port is a plain trait whose waiting methods return
`impl Future + Send` (ADR-0002). Such a trait cannot be a trait object,
because each implementation names its own future, so beside each port is
a twin, `Dyn…`, with the futures boxed, for the caller that chooses an
implementation at run time. A `dyn Dyn…` is the port again, and so are a
reference to a port, a `Box` of one and an `Arc` of one, so code written
against `impl Port` takes any of them with no wrapper type between.

That is the same dozen impls for every port, and a port that forgets one
is a port some caller cannot use. `port!` writes them from the trait:

```rust
use std::future::Future;
use std::time::Duration;

lunarlight_port::port! {
    /// What waits for a while to pass.
    pub trait Timer: Sync {
        /// Completes once `duration` has passed.
        fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send => sleep_boxed;
    }
    /// [`Timer`] as a trait object: every `Timer` is one.
    pub trait DynTimer;
}

struct Now;

impl Timer for Now {
    async fn sleep(&self, _: Duration) {}
}

let chosen: Box<dyn DynTimer> = Box::new(Now);
let _wait = chosen.sleep(Duration::from_secs(1));
```

`Boxed` is the future a twin's methods return. The macro is declarative
and the crate has no dependencies, so it costs a port's crate nothing to
build, on any target.

`poll_once` runs a port's future where nothing else would: a binding
that answers before its call returns, a fuzz target or a test, each with
an implementation that answers at once. It polls the future a single
time, with a waker that does nothing, so no runtime is brought in.

```rust
use std::task::Poll;

assert_eq!(lunarlight_port::poll_once(async { 7 }), Poll::Ready(7));
assert_eq!(
    lunarlight_port::poll_once(std::future::pending::<u8>()),
    Poll::Pending,
);
```

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
