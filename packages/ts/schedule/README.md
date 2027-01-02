# @nightworksio/lunarlight-schedule

Cron expressions and quiet hours read on the wall clock of a time zone, the
nights the clocks change included, as the Rust crate `lunarlight-schedule`
reads them. Pure TypeScript, with `@nightworksio/lunarlight-shared`,
`@nightworksio/lunarlight-calendar` and `@nightworksio/lunarlight-clock`; a
zone is its name in the IANA time zone database, read through `Intl`, which
Workers have.

```ts
import { systemClock } from '@nightworksio/lunarlight-clock';
import { Cron, Quiet, Schedule, ScheduleError, Weekly } from '@nightworksio/lunarlight-schedule';

const backup = new Schedule(Cron.parse('30 2 * * *'), 'Europe/Amsterdam');
backup.nextAfter(new Date('2026-03-28T12:00:00Z'));
// 2026-03-29T01:00:00.000Z, the instant the clocks jump over 02:30

const quiet = Quiet.parse('22:00-07:00', 'Europe/Amsterdam');
if (quiet.holdsNow(systemClock)) {
    const later = quiet.ends(new Date());
}

const week = Weekly.parse('Mon-Fri 22:00-07:00; Sat-Sun', 'Europe/Amsterdam');
week.stretch(new Date('2026-01-17T12:00:00Z'));
// from Friday 2026-01-16 at 22:00 to Monday's midnight, one stretch

try {
    Cron.parse('0 0 * * MON');
} catch (error) {
    if (error instanceof ScheduleError) {
        error.kind; // 'name'
    }
}
```

The two nights a year a wall clock is not a line are answered one way, for
schedules and windows alike:

- A time the clocks skip happens at the instant they jump, once however many
  skipped minutes a schedule names.
- A time the clocks repeat happens the first time it is reached.

The dialect is five fields of numbers, `*`, ranges, steps after `*` or a
range, and lists, with Sunday as `0` and `7`, or one of `@hourly`, `@daily`,
`@midnight`, `@weekly`, `@monthly`, `@yearly` and `@annually`, in at most
1024 bytes of UTF-8. Where both days are narrowed either is enough, and a
field that starts with `*` is not narrowed. A step of a whole hour or day,
`*/60` or `*/24`, names the first value alone, and a longer one is refused.

Names, `L`, `W`, `#`, `?`, a step after a single number, other shortcuts, a
sixth field and an expression that names only days its months never have are
each refused with their own kind. A zone `Intl` does not know is refused
with the `RangeError` `Intl` throws.

An `Interval` is an instant every so many minutes, for what cron cannot say:
`new Interval(90)` names each that is a whole number of ninety minutes after
1970, so two processes name the same ones. It reads no wall clock.

A `Weekly` window is quiet hours on chosen `Days`: parts joined by `;`, each
days (`Mon` to `Sun` in any case, alone or as ranges that may run past
Sunday, joined by `,`) and a window, or days alone for the whole of each day.
A part that crosses midnight is the day's it starts on.

The parts are joined on the wall clock and placed in the zone as a `Quiet`
window is, so parts that touch, overlap or are brought together by a skipped
stretch of the clock are one stretch. A window that holds every minute of the
week is refused as `always`, and days that are none as `days`. `Days.of` and
`holds` count the days as `Date#getDay` does, Sunday as 0.

The package answers `vectors/schedule/`, here and inside workerd. Its budget
is 5,100 bytes.

The arithmetic beneath is public for a caller that places its own times.

`instant` turns a `Wall`, a date and a time of day to the second, into the
instant it stands for in a zone, a skipped time read as a `Gap` says: `'jump'`,
as above, or `'shift'`, RFC 5545's reading with the offset from before the
gap, so half past two on the night the clocks go from two to three is half
past three. A wall clock that is no time the calendar has is refused with a
`RangeError`.

`weekday` counts the days of a week as cron does, the calendar's days from
1970 and back, its leap years and the days of a month are
`@nightworksio/lunarlight-calendar`'s, and `wallOf` reads an instant on a
zone's wall clock.

## The runtime's zones

The rules of a zone are the runtime's own IANA time zone database, read
through `Intl`, where the Rust crate reads the release `jiff` bundles,
which `jiff-tzdb` in `Cargo.lock` names. The zones of
`vectors/schedule/` were written from tzdata 2026f, as
`vectors/schedule/README.md` says.

A runtime with an older release can answer otherwise of a zone whose
rules changed since. `tools/runtime.test.ts` fails on such a runtime.
