# @nightworksio/lunarlight-backoff

How long to wait before trying again, how a wait is spread at random,
when to stop asking a service that keeps failing, and how fast requests
may come.
A client that tries again at once makes a failure worse, and clients that
failed together try again together; waiting longer each time and moving
each wait by a random share answers both. It works each wait out as the
Rust crate `lunarlight-backoff` does, and the shared vectors in
`vectors/backoff` hold both to that. Nothing of Node's, and of the other
packages only `bytes`, for a target's UTF-8: it runs in a Worker as it
does in Node.

```ts
import { Backoff, Jitter } from '@nightworksio/lunarlight-backoff';

const [high = 0, low = 0] = crypto.getRandomValues(new Uint8Array(2));
const drawn = (high << 8) | low;

const wait = Backoff.STANDARD.wait(failures, drawn);
await new Promise((resolve) => setTimeout(resolve, wait));

const spread = Jitter.TENTH.spread(4000, drawn);
```

- `Backoff` is a wait that doubles from its `first` to its `longest`, in
  milliseconds: `STANDARD` waits a second at first and a minute at most.
  Where it is jittered, each wait falls between half of it and all of it.
- `Jitter` moves a wait by a share of it either way, a tenth with `TENTH`,
  for a wait the client chose rather than one a service named.
- A draw is the caller's: two random bytes read as a big-endian number,
  from whatever source it has, so the rule needs none of its own. Where
  none can be made, `wait` is given none and does not move the wait.
  `share()` is the part of a wait a draw is.

`Breaker` is a circuit breaker: after a `Trip`'s failures in a row it
opens and refuses every request for a pause, the `Trip`'s `Backoff`
waits, and once a pause is over it lets one request at a time through as
a trial. It is a value that never changes and reads no clock: each call is
handed the time in milliseconds since 1970 and answers the breaker after
it, and `toJSON()` and `Breaker.from()` keep it as the same JSON the Rust
crate keeps, so isolates that share no memory keep one breaker in a
store, written back only where the store still holds what was read.

```ts
import { Breaker, Target, Trip } from '@nightworksio/lunarlight-backoff';

const trip = Trip.STANDARD;
const admitted = Breaker.from(JSON.parse(stored)).admit(trip, Date.now());
if (!admitted.admitted) {
    // Refused until admitted.until, without asking.
}
const failed = { kind: 'failed', target: Target.of(site) } as const;
const breaker = admitted.breaker.settle(trip, admitted, failed, Date.now(), drawn);
```

- Every answer short of a failure or a rate limit closes it. A failure
  about the target counted last is not counted again, a refusal for a
  rate limit opens it at once, and a request never sent says nothing.
  What is which is the caller's to say, who knows the service.
- A kept breaker that is not one is an `UnreadableBreaker`, of kind
  `unreadable`.

`Bucket` is a token bucket of a `Rate`: `burst` requests at once, and
one more each `every` milliseconds. It is kept as one instant, when it
is full again, so it needs no refilling, and `toJSON()` and
`Bucket.from()` keep it as `{ "full_at_ms" }`, the JSON the Rust crate
keeps: a limit on requests coming in is shared by every isolate that
reads the store. Like a breaker it never changes and reads no clock.

```ts
import { Bucket, Rate } from '@nightworksio/lunarlight-backoff';

const rate = new Rate(1000, 20);
const taken = Bucket.from(JSON.parse(stored)).take(rate, Date.now());
if (!taken.admitted) {
    // Refused: ask again in taken.wait milliseconds, or never where it is undefined.
}
// Keep taken.bucket where the store still holds what was read.
```

- A refused take changes nothing, a cost past the burst never goes, and
  a rate whose `every` is 0 paces nothing. `peek()` answers as a take
  would, and `giveBack()` returns what a later limit refused.
- `remaining` and `fullIn` are what a rate limit's fields say: how many
  requests it still holds, and how long until it is full.
- A kept bucket that is not one is an `UnreadableBucket`, of kind
  `unreadable`.

Every wait is worked out in whole milliseconds from a draw of 16 bits, so
the same draw gives the same wait in every language. A wait is at most
`MOST_WAIT`, 2^53 − 1 milliseconds; one longer, a negative one or one with
a fraction, or a draw outside 16 bits, is a `RangeError`. This package is
TypeScript alone: its arithmetic is a few lines, which a call into the wasm
module would cost more than.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
