---
goal: Wait, retry, schedule
---

# Time, chance and waiting

The time, random bytes and waiting handed in through ports, so a
component runs where there is no operating system and a test picks the
instant. Beside them: retries, dates, cron and calendars.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`clock`](#clock) | the ports the time is read and a wait is made through | yes | yes | yes |
| [`rand`](#rand) | the port random bytes are drawn through | yes | | |
| [`port`](#port) | the macro every port is written with | yes | | |
| [`backoff`](#backoff) | waits that double, jitter, a breaker, a token bucket | yes | yes | yes |
| [`lock`](#lock) | an async lock with no runtime, and one for each key | yes | | |
| [`calendar`](#calendar) | the Gregorian calendar as numbers | yes | | yes |
| [`schedule`](#schedule) | cron and quiet hours in a time zone | yes | yes | yes |
| [`ical`](#ical) | iCalendar files read, expanded and written | yes | yes | yes |

## `clock`

`Clock` reads the time and `Timer` waits, as two ports, since most
components only read. `SystemClock` is the host's. `Timeout` is a wait
that is more than no time, checked as the program is built:

<!-- from: crates/lunarlight-clock/src/timeout.rs -->

```rust
use lunarlight_clock::Timeout;

const CONNECT: Timeout = Timeout::seconds::<10>();
assert_eq!(CONNECT.get().as_secs(), 10);
```

A test hands in `StoppedClock` and `StoppedTimer` from
[`testkit`](testing.md#testkit). In PHP, `StoppedClock` is a PSR-20 clock
that stands still until it is moved:

<!-- from: bindings/php/tests/ClockClassesTest.php -->

```php
$clock = new StoppedClock(new DateTimeImmutable('2027-01-15T08:00:00.999Z'));
$clock->advance(2);
self::assertSame('2027-01-15T08:00:01.001000', $clock->now()->format('Y-m-d\TH:i:s.u'));
```

See the [crate README](../../crates/lunarlight-clock/README.md) and
[the spec](../spec/l0.md).

## `rand`

`Random` is the port, `SystemRandom` the host's source through
`getrandom`, and `draw` the two bytes every jittered wait takes. A test
hands in `FakeRandom::seeded`. See the
[crate README](../../crates/lunarlight-rand/README.md) and
[the spec](../spec/l0.md).

<!-- from: crates/lunarlight-rand/src/lib.rs -->

```rust
use lunarlight_rand::{Random, RandomError};

/// A token no one can guess, for a link or a key a person is sent.
fn token(random: &impl Random) -> Result<String, RandomError> {
    let bytes = random.bytes(32)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

// The host's own source, which the `system` feature turns on.
let sent = token(&lunarlight_rand::SystemRandom)?;
assert_eq!(sent.len(), 64);
```

## `port`

Every port is written with `port!`: a trait whose methods return
`impl Future + Send`, and a twin trait object a caller picks at run time.
No runtime, no `async-trait`.

<!-- from: crates/lunarlight-port/src/lib.rs -->

```rust
lunarlight_port::port! {
    /// What waits for a while to pass.
    pub trait Timer: Sync {
        /// Completes once `duration` has passed.
        fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send => sleep_boxed;
    }
    /// [`Timer`] as a trait object: every `Timer` is one.
    pub trait DynTimer;
}
```

See the [crate README](../../crates/lunarlight-port/README.md) and
[the spec](../spec/l0.md).

## `backoff`

A wait that doubles from a first to a longest, spread at random between
half and all of it so clients that failed together do not ask again
together.

<!-- from: crates/lunarlight-backoff/src/lib.rs -->

```rust
use std::time::Duration;

use lunarlight_backoff::{Backoff, Jitter};

assert_eq!(Backoff::STANDARD.wait(2, Some(32_768)), Duration::from_secs(3));
assert_eq!(Backoff::STANDARD.wait(2, None), Duration::from_secs(4));
assert_eq!(Jitter::TENTH.spread(Duration::from_secs(4), 0), Duration::from_millis(3_600));
```

<!-- from: bindings/php/tests/BackoffClassesTest.php -->

```php
$backoff = new Backoff(1000, 60_000);
// Made with no jitter named, it is not jittered: a draw does not move its wait.
self::assertSame([1000, 60_000, false], [$backoff->first, $backoff->longest, $backoff->jitter]);
self::assertSame([1000, 8000, 60_000], [$backoff->wait(0), $backoff->wait(3), $backoff->wait(9)]);
```

<!-- from: packages/ts/backoff/test/backoff.test.ts -->

```ts
expect(Backoff.STANDARD.wait(1, 32_768)).toBe(1500);
expect(Backoff.STANDARD.wait(2, 32_768)).toBe(3000);
expect(Backoff.STANDARD.wait(2)).toBe(4000);
```

Beside it, as plain values a store can hold: `Breaker`, a circuit breaker
opened by a `Trip`'s failures, and `Bucket`, a token bucket of a `Rate`.
[`pace`](egress.md#pace) runs them in front of an `Http`. See the
[crate README](../../crates/lunarlight-backoff/README.md),
[the spec](../spec/l0.md) and [`vectors/backoff`](../../vectors/backoff).

## `lock`

`Lock` holds a value for one holder at a time, and the others wait their
turn as futures, with no runtime. The turn goes to whoever came first, and
a wait that is dropped gives up its place:

<!-- from: crates/lunarlight-lock/src/lib.rs -->

```rust
let lock = Lock::new(vec![1]);
let mut context = Context::from_waker(Waker::noop());

// Free, so whoever asks first holds it.
let mut held = lock.try_lock().expect("a free lock is taken");
held.value().push(2);

// Held, so the next waits, and has the turn once the first lets go.
let mut next = pin!(lock.lock());
assert!(next.as_mut().poll(&mut context).is_pending());
drop(held);
```

`Keyed` is a lock for each key, such as a path or an account. A key is
kept only while it is held or waited for, and the keys kept at once are
bounded:

<!-- from: crates/lunarlight-lock/src/lib.rs -->

```rust
let locks = Keyed::within(Limits::new().keys(1));
let held = locks.try_lock("notes/1").expect("one key fits");
assert!(held.is_some());

// A second key is one too many, and is refused without being kept.
let refused = locks.try_lock("notes/2").expect_err("the bound is one key");
assert_eq!(refused.kind(), "too_many_keys");
```

It reaches no further than its process. [`claim`](storage.md#claim) is the
lock between processes. See the [crate README](../../crates/lunarlight-lock/README.md) and
[the spec](../spec/l0.md).

## `calendar`

A date as the days from 1 January 1970, and back, with leap years, the
days of a month and the day of the week.

<!-- from: crates/lunarlight-calendar/src/lib.rs -->

```rust
use lunarlight_calendar::{civil, days, days_in, leap, weekday};

assert_eq!(days(2000, 3, 1), Some(11_017));
assert_eq!(days(2100, 2, 29), None);
assert_eq!(civil(11_017), (2000, 3, 1));
assert_eq!(days_in(2100, 2), 28);
assert_eq!(days_in(2000, 2), 29);
assert!(leap(2000) && !leap(2100));
assert_eq!(weekday(11_017), 2);
```

See the [crate README](../../crates/lunarlight-calendar/README.md) and
[the spec](../spec/l0.md).

## `schedule`

Cron and quiet hours, read on the wall clock of a zone. A time the
clocks skip happens at the jump; a time they repeat happens the first
time it is reached.

<!-- from: crates/lunarlight-schedule/src/lib.rs -->

```rust
use jiff::Timestamp;
use jiff::tz::TimeZone;
use lunarlight_schedule::{Cron, Schedule};

let zone = TimeZone::get("Europe/Amsterdam")?;
let nightly = Schedule::new(Cron::parse("30 2 * * *")?, zone);

// On 29 March 2026 the clocks go from two to three, at 01:00 UTC.
let spring: Timestamp = "2026-03-28T12:00:00Z".parse()?;
assert_eq!(nightly.next_after(spring), Some("2026-03-29T01:00:00Z".parse()?));
```

<!-- from: bindings/php/tests/ScheduleClassesTest.php -->

```php
$schedule = new Schedule(Cron::parse('@daily'), 'Europe/Amsterdam');
$fires = $schedule->fires(new DateTimeImmutable('2026-01-01T12:00:00Z'));
```

<!-- from: packages/ts/schedule/test/schedule.test.ts -->

```ts
const daily = new Schedule(Cron.parse('@daily'), 'UTC');
expect(daily.next(new StoppedClock(utc('2026-01-15T00:00:00Z')))).toEqual(
    utc('2026-01-16T00:00:00Z'),
);
```

What is here:

- `Cron`: five fields or `@hourly`, `@daily`, `@midnight`, `@weekly`,
  `@monthly`, `@yearly` or `@annually`, read within `MOST_BYTES`. Names,
  `L`, `W`, `#`, `?`, a step after a single number and a sixth field are
  refused, each with its own `Error`.
- `Schedule`: the next instant after another or after a clock's now,
  and `fires`, every one in order.
- `Interval`: an instant every so many minutes, counted from 1970, so that
  every process names the same ones: every seven, or every ninety.
- `Quiet` (`22:00-07:00`) and `Weekly` (`Mon-Fri 22:00-07:00; Sat-Sun`):
  whether an instant is inside, and the `Stretch` it is in.
- `instant`, a wall-clock time placed in a zone with the `Gap` rule you
  pick.

A Moth application runs a job by either with `App::schedule`:
[scheduled jobs](../moth/routing.md#scheduled-jobs). See the
[crate README](../../crates/lunarlight-schedule/README.md),
[the spec](../spec/l1.md) and [`vectors/schedule`](../../vectors/schedule).

## `ical`

iCalendar (RFC 5545) read within bounds, recurrences expanded in their
zone, and written so nothing in a value starts a property of its own.

<!-- from: crates/lunarlight-ical/src/lib.rs -->

```rust
let stamp: Timestamp = "2026-12-03T10:00:00Z".parse().unwrap();
let event = Event::new("a@example.com", stamp)
    .with_start(When::Date(date(2026, 12, 24)))
    .with_summary("Closed; back\non the 27th");
let written = Calendar::new("-//Example//Shop//EN")
    .with_event(&event)
    .unwrap()
    .write()
    .unwrap();
assert!(written.contains("\r\nSUMMARY:Closed\\; back\\non the 27th\r\n"));

let read = Calendar::read(written.as_bytes(), Limits::new()).unwrap();
let events = read.events().strict().unwrap();
assert_eq!(events[0].summary(), Some("Closed; back\non the 27th"));
```

An event that cannot be read, such as a stranger's invitation at no time or
in a zone nobody knows, hides no other. Each answer leaves it out and says so
in `unread`. `strict` refuses in its place.

Ask `busy` when a calendar is taken. Its `periods` refuses where an event was
left out or the answer was cut short, so you never offer a time that may be
taken. To offer one all the same, take `at_least` and say what it may miss.

A weekly meeting stays at nine across the change of the clocks:

<!-- from: packages/ts/ical/test/expand.test.ts -->

```ts
const file = event(
    'DTSTART;TZID=Europe/Amsterdam:20261019T090000',
    'DURATION:PT1H',
    'RRULE:FREQ=WEEKLY',
);
expect(starts(file, '2026-10-19T00:00:00Z', '2026-11-03T00:00:00Z')).toEqual([
    '2026-10-19T07:00:00.000Z',
    '2026-10-26T08:00:00.000Z',
    '2026-11-02T08:00:00.000Z',
]);
```

In PHP, on the clock of the zone the event names:

<!-- from: bindings/php/tests/IcalClassesTest.php -->

```php
$event = new Event('standup@acme.example', new DateTimeImmutable('2026-03-01T00:00:00Z'))
    ->withStart(When::zoned(2026, 3, 27, 9, 0, 0, 'Europe/Amsterdam'))
    ->withDuration(new Duration(false, 0, 900))
    ->withSummary('Stand-up; bring coffee')
    ->withRule(new Rule('FREQ=DAILY;COUNT=4'));
$file = new Calendar(self::PRODUCT)->withEvent($event)->withTimeZones()->write();
```

See the [crate README](../../crates/lunarlight-ical/README.md),
[the spec](../spec/l2-text.md) and [`vectors/ical`](../../vectors/ical).
