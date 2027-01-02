# lunarlight-schedule

When a cron expression or an interval fires, and whether a quiet window
holds, in Python, with the engine of the Rust crate `lunarlight-schedule`,
reached through `lunarlight-native`.

```python
from lunarlight.schedule import Zone, cron, interval

amsterdam = Zone.named("Europe/Amsterdam")
amsterdam.fires("30 2 * * *", after="2026-01-10T12:00:00Z", count=2)
# ['2026-01-11T01:30:00Z', '2026-01-12T01:30:00Z']
amsterdam.quiet("22:00-07:00", ["2026-01-10T23:00:00Z"])[0].holds  # True
```

A `Zone` is made once and kept: `Zone.named` reads the time zone database
the engine carries, so every machine reads the same rules, and `Zone.tzif`
the bytes of a zone's file. `fires` answers the first instants an
expression fires at, `quiet` and `weekly` the stretch of a window each
instant is in or comes before, and `instant` what a time on the wall clock
stands for where the clocks skip or repeat it.

`cron` reads an expression into its fields, and `interval` fires every so
many minutes, which no zone has a say in.

An instant is a `datetime` with its offset from UTC, of which a part of a
millisecond is cut toward the past, and is answered in UTC; one without an
offset is refused.

An expression, a window or an interval that is none raises `ScheduleError`,
whose `kind` every language shares and whose `field` names the field it is
about.

Every answer is the engine's, the answer of the Rust crate and of every
binding to the cases of `vectors/schedule/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
