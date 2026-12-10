# nightworksio/lunarlight-schedule

Cron expressions and quiet hours read on the wall clock of a time zone, the
nights the clocks change included, as the Rust crate `lunarlight-schedule`
reads them. PHP 8.4, and `nightworksio/lunarlight-clock`.

```php
use Lunarlight\Clock\SystemClock;
use Lunarlight\Schedule\Cron;
use Lunarlight\Schedule\Quiet;
use Lunarlight\Schedule\Schedule;
use Lunarlight\Schedule\ScheduleError;

$zone = new DateTimeZone('Europe/Amsterdam');
$backup = new Schedule(Cron::parse('30 2 * * *'), $zone);
echo $backup->nextAfter(new DateTimeImmutable('2026-03-28T12:00:00Z'))->format(DATE_ATOM);
// 2026-03-29T01:00:00+00:00, the instant the clocks jump over 02:30

$quiet = Quiet::parse('22:00-07:00', $zone);
if ($quiet->holdsNow(new SystemClock())) {
    $later = $quiet->ends(new DateTimeImmutable());
}

try {
    Cron::parse('0 0 * * MON');
} catch (ScheduleError $error) {
    echo $error->kind; // name
}
```

The two nights a year a wall clock is not a line are answered one way, for
schedules and windows alike:

- A time the clocks skip happens at the instant they jump, once however many
  skipped minutes a schedule names.
- A time the clocks repeat happens the first time it is reached.

The dialect is five fields of numbers, `*`, ranges, steps after `*`, a range
or a number, and lists, with Sunday as `0` and `7`, or one of `@hourly`,
`@daily`, `@weekly` and `@monthly`, in at most 1024 bytes. Where both days
are narrowed either is enough, and a field that starts with `*` is not
narrowed. Names, `L`, `W`, `#`, `?`, other shortcuts, a sixth field and an
expression that names only days its months never have are each refused with
their own kind. The zone is a `DateTimeZone`, read from the database PHP
carries. The package answers `vectors/schedule/`.

The arithmetic beneath is public for a caller that places its own times:
`Zone::instant` turns a `Wall`, a date and a time of day to the second, into
the instant it stands for in a zone, a skipped time read as a `Gap` says:
`Gap::Jump`, as above, or `Gap::Shift`, RFC 5545's reading with the offset
from before the gap, so half past two on the night the clocks go from two to
three is half past three. `Calendar` counts days from 1970 both ways and
names a day's weekday and a month's length.
