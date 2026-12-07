# nightworksio/lunarlight-clock

The clock a component reads the time from, as in the Rust crate
`lunarlight-clock`, and one that stands still for a test. PHP 8.4, and no
other package.

```php
use Lunarlight\Clock\Clock;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Clock\SystemClock;

function stamped(Clock $clock): string
{
    return $clock->now()->format(DATE_RFC3339_EXTENDED);
}

stamped(new SystemClock()); // the machine's time, in UTC

$clock = new StoppedClock(new DateTimeImmutable('2027-01-15T08:00:00Z'));
$clock->advance(1500);
stamped($clock); // 2027-01-15T08:00:01.500+00:00
```

- `Clock` is the one method a component asks, `now()`. It has the shape of
  PSR-20's `ClockInterface`, so one class can be both, without this package
  needing PSR-20.
- `SystemClock` is the machine's time, in UTC.
- `StoppedClock` tells the time it was given until it is `set` to another,
  or moved by `advance`, in milliseconds, forwards or back.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
