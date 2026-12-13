# @nightworksio/lunarlight-schedule

Cron expressions and quiet hours read on the wall clock of a time zone, the
nights the clocks change included, as the Rust crate `lunarlight-schedule`
reads them. Pure TypeScript, with `@nightworksio/lunarlight-bytes`,
`@nightworksio/lunarlight-calendar` and `@nightworksio/lunarlight-clock`; a
zone is its name in the IANA time zone database, read through `Intl`, which
Workers have.

```ts
import { systemClock } from '@nightworksio/lunarlight-clock';
import { Cron, Quiet, Schedule, ScheduleError } from '@nightworksio/lunarlight-schedule';

const backup = new Schedule(Cron.parse('30 2 * * *'), 'Europe/Amsterdam');
backup.nextAfter(new Date('2026-03-28T12:00:00Z'));
// 2026-03-29T01:00:00.000Z, the instant the clocks jump over 02:30

const quiet = Quiet.parse('22:00-07:00', 'Europe/Amsterdam');
if (quiet.holdsNow(systemClock)) {
    const later = quiet.ends(new Date());
}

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

The dialect is five fields of numbers, `*`, ranges, steps after `*`, a range
or a number, and lists, with Sunday as `0` and `7`, or one of `@hourly`,
`@daily`, `@weekly` and `@monthly`, in at most 1024 bytes of UTF-8. Where
both days are narrowed either is enough, and a field that starts with `*` is
not narrowed. Names, `L`, `W`, `#`, `?`, other shortcuts, a sixth field and an
expression that names only days its months never have are each refused with
their own kind. A zone `Intl` does not know is refused with the `RangeError`
`Intl` throws. The package answers `vectors/schedule/`, here and inside
workerd. Its budget is 3,700 bytes.

The arithmetic beneath is public for a caller that places its own times:
`instant` turns a `Wall`, a date and a time of day to the second, into the
instant it stands for in a zone, a skipped time read as a `Gap` says: `'jump'`,
as above, or `'shift'`, RFC 5545's reading with the offset from before the
gap, so half past two on the night the clocks go from two to three is half
past three. A wall clock that is no time the calendar has is refused with a
`RangeError`. `weekday` and `leap` count the calendar, whose days from 1970
and back and days of a month are `@nightworksio/lunarlight-calendar`'s, and
`wallOf` reads an instant on a zone's wall clock.
