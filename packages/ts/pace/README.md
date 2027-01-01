# @nightworksio/lunarlight-pace

How fast and how many requests go out, and which are sent again.
A run that probes a service sends as fast as its loop turns, and a loop
that goes wrong sends without end.

- `Pace` holds the requests of a run to a `Rate` and refuses them once its
  `Budget` is spent.
- `AtOnce` holds them to so many under way at once.
- `Retrying` sends one again where it failed in a way that may pass.
- `Breaking` stops asking a service that keeps failing.
- `Gate` is what `AtOnce` holds: so many through at once, for work other
  than a request.
- `Failure` says why a piece of work was not done and whether trying
  again may do it.
- `Tries` says how often work is tried, and `Tries.decide` how long it
  waits before its next try after a `Failure`, or throws the `GivenUp`
  that says why there is none.

Each answers as the Rust crate `lunarlight-pace` does, and the shared
vectors in `vectors/pace` hold both to that. It reads a request and an
answer as the `http` package writes them, waits by `backoff`'s rules and
reads the time through `clock`'s: it runs in a Worker as it does in Node.

```ts
import { systemClock, systemTimer } from '@nightworksio/lunarlight-clock';
import { AtOnce, Budget, Pace, Rate, Retrying } from '@nightworksio/lunarlight-pace';

const paced = new Pace(
    send,
    systemClock,
    systemTimer,
    new Rate(1000, 5),
    Budget.UNLIMITED.requests(500),
);
const held = new AtOnce(paced.send, 4);
const retrying = new Retrying(held.send, systemClock, systemTimer);

const response = await retrying.send(request);
```

Each wraps a `Send`, a function from a request to its answer, and has
one of its own, so they stack.

A request is given up by the `AbortSignal` its `Sending` carries, the
second argument of a `Send` as it is of `fetch`: each hands it to the
sender it wraps, and a wait for a turn, a place or a sending again ends
with the signal's reason. A request given up before it is sent is not
counted as sent, a turn no later request waits behind being given back.

A request that is sent again is sent through the rest each time, so
`Retrying` goes outside, `Breaking` next, then `AtOnce` and `Pace`: each
sending is let through or refused by the breaker, takes a place, waits its
turn and counts against the budget, and a request waiting to be sent again
holds no place.

- `Pace` takes requests in the order they came, a `Rate`'s `burst` at
  once and one more each `every` milliseconds; a clock set back counts as
  no time passed. Past either of its `Budget`'s limits a request is
  refused and not sent, as an `HttpError` of kind `refused` whose reason
  names the limit and nothing of the request, and `spent()` says which,
  as a `Spent`. A request counts once it is let through, answered or not;
  the bytes are those of the answers' bodies.
- `AtOnce` holds requests to so many under way at once. A request waits
  for its place until it has it, or until it is given up.
- `Retrying` sends a request again as a `Retry` says: `attempts` counts
  every sending, the first included, and a wait doubles from `wait` to
  `longest`. A failure of the server's own other than `501`, no
  connection, one that broke off, and a rate limit that names when to ask
  again are sent again, a timeout only where `timedOut` says so, and a
  request refused before it left never is; only a request that `repeats`
  is. A wait a service names, in `Retry-After`, its rate-limit fields or,
  through a `Hint`, its body, is waited for that long and is not waited
  for where it is longer than `longest`; one the sender chose is moved by
  a `Jitter` where it is `jittered`. A deadline, fixed with `until` or
  read again before each wait with `untilRead`, is read on the clock, and
  no wait is taken that would end past it. `Retrying.once` sends each
  request once, and `withoutClock` makes one that can set no deadline,
  for a host that gives no clock. A `Decision` of the caller's own, which
  `Retry` is one of, is asked of every sending in its place, and
  `againHeard` asks a `Retry` of an answer no `Send` handed back.
- `Breaking` keeps `backoff`'s `Breaker` through a `Kept`, which writes
  only where the store still holds what was read, so isolates share one
  breaker; `Held` keeps one in memory. `outcome` says what an answer is
  to it, and a refusal is a `Tripped`, open, trying or unkept: a store
  that cannot be read or written refuses every request. A request given
  up as it goes says nothing to it, so a trial it was is given back.

`Allowance` is what a run may spend in a `Currency` the caller names:
tokens, characters, requests or bytes. A piece of work reserves its
estimate before it starts and settles to what it came to; one the
allowance cannot pay for is refused before it starts, as `Overdrawn`,
which names the unit and the numbers and nothing of the work.

```ts
import { Allowance, Currency, Overdrawn, measured } from '@nightworksio/lunarlight-pace';

const allowance = new Allowance(Currency.TOKENS, 100_000);
const reserved = allowance.reserve(estimate);
try {
    reserved.settle(await work());
} catch (error) {
    reserved.release();
    throw error;
}
```

- Reservations out at once hold what they reserved, so callers that share
  one cannot together reserve more than is left. One settled past its
  estimate is counted past the most, and one released costs nothing.
  Where a reservation is let go of without either, `drop()` counts it at
  its estimate, since its work may have been done; the first of the
  three is the one that counts.
- A text is counted in `lines`' `Measure`, which this package names too:
  `measured(text, measure)`.

A `Spent`, an `Overdrawn`, a `Tripped`, a `KeptError` and a `Failure`
explain themselves as a `Problem` for the code the caller gives. None says
anything of a request but its kind, and the reason a store gave is told
with its secrets withheld, as a failure's reason is.

Every wait the sender chooses is in whole milliseconds, as `backoff`'s are,
and a wait a service names keeps its fraction, read to the nanosecond as
Rust reads it; the vectors check each against Rust's.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
