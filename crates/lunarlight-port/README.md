# lunarlight-port

Layer 0, base: the plumbing every port of Lunarlight has, written once.

A port is a plain trait whose waiting methods return
`impl Future + Send` (ADR-0002). Such a trait cannot be a trait object,
because each implementation names its own future, so beside each port is
a twin, `Dyn…`, with the futures boxed, for the caller that chooses an
implementation at run time.

A `dyn Dyn…` is the port again, and so are a reference to a port, a
`Box` of one and an `Arc` of one, so code written against `impl Port`
takes any of them with no wrapper type between.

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

A connection is a port too: one stream or socket, held by one task at a
time, whose waiting methods take `&mut self`. It is written with `Send`
where a service is written with `Sync`, and gets the forwards that fit
it, for `&mut` and `Box`:

```rust
use std::future::Future;

lunarlight_port::port! {
    /// Bytes that arrive in turn.
    pub trait Source: Send {
        /// The next bytes into `buffer`, and how many.
        fn read(&mut self, buffer: &mut [u8]) -> impl Future<Output = usize> + Send => read_boxed;
    }
    /// [`Source`] as a trait object: every `Source` is one.
    pub trait DynSource;
}

struct Sevens;

impl Source for Sevens {
    async fn read(&mut self, buffer: &mut [u8]) -> usize {
        buffer.fill(7);
        buffer.len()
    }
}

let mut chosen: Box<dyn DynSource> = Box::new(Sevens);
let mut buffer = [0; 2];
let _read = chosen.read(&mut buffer);
```

`Boxed` is the future a twin's methods return. The macro is declarative
and the crate has no dependencies, so it costs a port's crate nothing to
build, on any target.

`poll_once` runs a port's future where nothing else would: a binding
that answers before its call returns, a fuzz target or a test, each with
an implementation that answers at once. It polls the future a single
time, with a waker that does nothing, so no runtime is brought in.

`first` waits for whichever of two futures is done first, which is how a
read is given up on at a deadline the caller's own timer keeps: the
connection's read is cancelled where it stands, and a connection whose
reads lose nothing when they are can be read again.

`all` does several pieces of work beside each other, so that a slow one
holds none of the others up, and is done once each of them is.

```rust
use std::task::Poll;

use lunarlight_port::{Raced, first};

let raced = first(std::future::pending::<u8>(), async { "late" });
assert_eq!(lunarlight_port::poll_once(raced), Poll::Ready(Raced::Other("late")));
assert_eq!(lunarlight_port::poll_once(async { 7 }), Poll::Ready(7));
assert_eq!(
    lunarlight_port::poll_once(std::future::pending::<u8>()),
    Poll::Pending,
);
```

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
