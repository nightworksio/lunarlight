# LunarlightSchedule

When a cron expression or an interval fires, and whether quiet hours hold a
message back, in a time zone with its changes of the clock.

```swift
import Foundation
import LunarlightSchedule

let zone = try Zone(named: "Europe/Amsterdam")
let nightly = Schedule(try Cron("30 2 * * *"), in: zone)
try nightly.next(after: Date())

let quiet = try QuietHours("22:00-07:00", in: zone)
try quiet.hold(Date())          // whether it is quiet
try quiet.end(at: Date())       // when it no longer is
```

An interval is every so many minutes, counted from 1970 in UTC, so each
process names the same instants. It says what a cron expression cannot,
whose steps start over each hour, and needs no zone:

```swift
try Interval(minutes: 90).next(after: Date())
```

A zone is read from the database the engine carries, by its name or from a
`TimeZone`, or from the bytes of a TZif file. The database is linked only
into an application that names a zone.

A wall time the clock passes over is read as `Zone.Gap` says. A refusal is a
`ScheduleError`, which names the field of the expression.

Every answer is the engine's, the Rust crate `lunarlight-schedule`, and `swift
test` holds the module to the vectors of `vectors/schedule/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
