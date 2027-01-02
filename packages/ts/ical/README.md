# @nightworksio/lunarlight-ical

iCalendar (RFC 5545) files read within bounds and written so that nothing in
a value can start a property of its own.

A calendar file is a feed one application exports and another reads: a
booking site's nights, a CalDAV server's week, an invitation sent by mail.
Every writer that puts a person's words into one by hand gets two things
wrong sooner or later: a line break in a title starts a property of the
title's choosing, and a fold in the middle of a character leaves a reader
half a letter.

It answers as the Rust crate `lunarlight-ical` does, and the shared vectors in
`vectors/ical` hold both to that, in Node and inside workerd.

```ts
import { Calendar, Event, Limits, Property, When } from '@nightworksio/lunarlight-ical';

const event = Event.new('booking-1@example.com', new Date())
    .withStart(When.zoned(2027, 3, 6, 10, 0, 0, 'Europe/Amsterdam'))
    .withEnd(When.zoned(2027, 3, 6, 10, 30, 0, 'Europe/Amsterdam'))
    .withSummary('Viewing; bring ID\nGround floor')
    .withStatus('CONFIRMED');
const file = Calendar.new('-//Example//Viewings//EN')
    .withProperty(Property.raw('METHOD', 'PUBLISH'))
    .withEvent(event)
    .write(); // 'BEGIN:VCALENDAR\r\n…SUMMARY:Viewing\\; bring ID\\nGround floor\r\n…'

for (const read of Calendar.read(bytes, new Limits().properties(10_000)).events().events) {
    read.start(); // a When: a day, a moment in UTC, a zoned or a floating time
    read.status(); // 'CANCELLED' takes no time
}
```

- `Calendar.read` reads one calendar, and `Calendar.readAll` a stream of
  several, from bytes or from a text, within `Limits` of the file's bytes, a
  line once its folds are joined, its components, its properties, its
  parameter values and how deep components nest, each byte counted in UTF-8
  as in Rust. A line ends at `\r\n`, `\n` or a lone `\r`, and folds are
  joined before a line is read as UTF-8, so a character a writer cut in two
  reads whole; half of a surrogate pair in a text is refused as `not_text`.
  A line that is no content line, a component left open or ended out of
  turn, and a property outside every component are each an `IcalError` whose
  `kind` names it, with its `place`: `at`, the first byte of its content
  line, a byte order mark counted, and `line`, the line that starts on.
- `Calendar.events()` reads each `VEVENT` into an `Event`: its identity, its
  stamp and version, its start, end or `Duration`, its texts, its status and
  transparency, its `Rule`s, `RDATE`s, `EXDATE`s and `RECURRENCE-ID`, its
  `Alarm`s, and every other property and component as written. The times an
  event is placed by or recurs by, and when its alarms fire, keep it from
  being read where they cannot be; any other property that is not its type is
  kept as written. `Calendar.freeBusy()` reads each `VFREEBUSY` into a
  `FreeBusy`, its times moments in UTC and its stretches merged by type, and
  `withFreeBusy` writes one.
- `calendar.occurrences(new Window(from, until), lookup)` expands every event
  within the window, as the crate does: on the wall clock of its start, a
  time the clocks skip moved on by the gap and one they repeat the first,
  each `TZID` the file's own `VTIMEZONE` or else the IANA zone `lookup`
  names, through `Intl` and `@nightworksio/lunarlight-schedule`, an unknown
  one and one of more than 256 bytes passing its event over. A rule
  names at most 10,000 times, none before the earliest that can reach the
  window, and examines at most a 400-year cycle of days; the walks of one
  expansion name at most 200,000 times and take at most 32 cycles' steps
  together, each `RDATE`, a zone's among them, a time, each `EXDATE` a step and each period
  wholly before the window a step; a rule with a `COUNT` whose periods each hold as many times
  counts those before the window by division; an expansion answers the earliest 10,000 occurrences, walks no
  rule past the latest it holds, and says when a bound cut it short. A
  window's bounds are each a `Date` or nanoseconds from 1970 in a `bigint`,
  and are held to the nanosecond, as the crate holds them.
  `withTimeZones(lookup)` and `timeZone` write a `VTIMEZONE` for the years
  the events span.
- `calendar.alarms(window, lookup)` lists the instants the alarms fire at
  within the window, a length's days on the clock of the event's times, for
  each time the event happens and with their repeats, none for a cancelled
  event, the earliest 10,000 at most, after at most 1,000,000 instants worked out.
  `calendar.busy(window, lookup)` gives the stretches the events take: not
  a `TRANSPARENT` or `CANCELLED` one, `BUSY-TENTATIVE` apart, cut to the
  window and merged where they overlap or touch, each
  `BusyPeriod` from and until nanoseconds from 1970, as a window's bounds
  are; a free/busy answer writes them to the second.
- An event that cannot be read, or that names a zone nobody knows, hides no
  other, as an invitation is a stranger's. `events`, `occurrences`, `alarms`
  and `busy` each leave it out whole and list why as `unread`, each an
  `IcalError` as `value` or `zone` with its line. `strict()` throws the first
  in its place.
- A time that is taken is never called free in silence: `busy(…).periods()`
  throws where an event was left out, or as `cut_short` where the answer was
  cut short, and `busy(…).atLeast` is what is known to be taken.
- `escaped`, `unescaped` and `fold` are what the writer uses: a text escaped
  as RFC 5545 asks, and a line folded at 75 octets of UTF-8, never inside a
  character. A parameter's value is written with RFC 6868's `^n`, `^'` and
  `^^`, and quoted where it must be. A name that is not letters, digits and
  `-`, and a raw value with a control character, are refused rather than
  written.
- What it writes, it reads: an event with a rule and no start, or a time it
  recurs at of another kind than its start, is refused as `recurrence`, and
  `FREEBUSY` and a zone's `RDATE` are written at most
  `MOST_VALUES_OF_A_PROPERTY` values to a property.
- Every part is held in a private field, so neither a log of a calendar, a
  component, a property, an event, an alarm or a free/busy answer nor
  `JSON.stringify` shows what a value says.

## The runtime's zones

The rules of a zone are the runtime's own IANA time zone database, read
through `Intl`, where the Rust crate reads the release `jiff` bundles,
which `jiff-tzdb` in `Cargo.lock` names. The zones of `vectors/ical/`
and `vectors/schedule/` were written from tzdata 2026f, as
`vectors/schedule/README.md` says.

A runtime with an older release can answer otherwise of a zone whose
rules changed since. `tools/runtime.test.ts` fails on such a runtime.
