# @nightworksio/lunarlight-clock

The clock a component reads the time from, as in the Rust crate
`lunarlight-clock`, and one that stands still for a test. No other package,
and nothing of Node's: it runs in a Worker as it does in Node.

```ts
import { type Clock, StoppedClock, systemClock } from '@nightworksio/lunarlight-clock';

const stamped = (clock: Clock) => clock.now().toISOString();

stamped(systemClock); // the host's time

const clock = new StoppedClock(new Date('2027-01-15T08:00:00Z'));
clock.advance(1500);
stamped(clock); // 2027-01-15T08:00:01.500Z
```

- `Clock` is the one method a component asks, `now()`.
- `systemClock` is the host's time.
- `StoppedClock` tells the time it was given until it is `set` to another, or
  moved by `advance`, in milliseconds, forwards or back. Each answer is a
  `Date` of its own, so that changing one changes no other.
