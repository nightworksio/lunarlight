# schedule

When a cron expression or an interval fires and whether a quiet window
holds, in Go, with the engine of the Rust crate `lunarlight-schedule`,
embedded in the module `github.com/nightworksio/lunarlight-go`.

```go
import "github.com/nightworksio/lunarlight-go/schedule"

zone, err := schedule.NamedZone(ctx, "Europe/Amsterdam")
defer zone.Close()
fired, err := zone.Fires(ctx, "30 2 * * *", "2026-03-28T00:00:00Z", 3)
stretches, err := zone.Quiet(ctx, "22:00-07:00", []string{"2026-03-29T01:30:00Z"})
instant, there, err := zone.Instant(ctx, "2026-03-29T02:30:00", schedule.Jump)
```

`ReadCron` reads a cron expression, and `Interval` the instants an interval
fires at, which no zone has a say in.

A `Zone`, by its name in the time zone database the engine carries or from its
file with `ZoneFromTZif`, answers when an expression fires on its wall clock,
the stretch of a quiet window an instant is in or comes before, of every day or
of chosen days of the week, and the instant a time on its wall clock stands
for, every gap and fold of its clocks as the engine reads them.

Every instant is the RFC 3339 text of one. What the engine refuses is an
`*Error`, whose `Kind` every language shares, with the `Field` of the
expression it is about, and its message quotes nothing of the text.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/schedule/`, which `go test`
runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
