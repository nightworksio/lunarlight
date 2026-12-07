# @nightworksio/lunarlight-backoff

How long to wait before trying again, and how a wait is spread at random.
A client that tries again at once makes a failure worse, and clients that
failed together try again together; waiting longer each time and moving
each wait by a random share answers both. It works each wait out as the
Rust crate `lunarlight-backoff` does, and the shared vectors in
`vectors/backoff` hold both to that. No other package, and nothing of
Node's: it runs in a Worker as it does in Node.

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
