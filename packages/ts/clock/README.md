# @nightworksio/lunarlight-clock

The clock a component reads the time from and the timer it waits through,
as in the Rust crate `lunarlight-clock`, and a clock and a timer that stand
still for a test. No other package,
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
- `Timer` is what a component that waits is handed, apart from the clock
  so that one that only reads the time is handed none: `sleep(ms)`
  answers once that long has passed. `systemTimer` is the host's
  `setTimeout`, which a wait longer than it takes at once, about 24.8
  days, is waited through in turns, so it is never cut short.
- `StoppedTimer` waits no real time: each wait moves the `StoppedClock` it
  is given on by as long as it is, at once, and `waits()` lists them, so
  code that waits is tested at the times it reads.
