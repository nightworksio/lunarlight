# nightworksio/lunarlight-ical

iCalendar (RFC 5545) files read within bounds and written so that nothing in
a value can start a property of its own. A calendar file is a feed one
application exports and another reads: a booking site's nights, a CalDAV
server's week, an invitation sent by mail. Every writer that puts a
person's words into one by hand gets two things wrong sooner or later: a line
break in a title starts a property of the title's choosing, and a fold in the
middle of a character leaves a reader half a letter. It answers as the Rust
crate `lunarlight-ical` does, and the shared vectors in `vectors/ical` hold
both to that. PHP 8.4, and nothing else.

```php
use Lunarlight\Ical\Calendar;
use Lunarlight\Ical\Event;
use Lunarlight\Ical\Limits;
use Lunarlight\Ical\Property;
use Lunarlight\Ical\Status;
use Lunarlight\Ical\When;

$event = Event::new('booking-1@example.com', new DateTimeImmutable())
    ->withStart(When::zoned(2027, 3, 6, 10, 0, 0, 'Europe/Amsterdam'))
    ->withEnd(When::zoned(2027, 3, 6, 10, 30, 0, 'Europe/Amsterdam'))
    ->withSummary("Viewing; bring ID\nGround floor")
    ->withStatus(Status::Confirmed);
$file = Calendar::new('-//Example//Viewings//EN')
    ->withProperty(Property::raw('METHOD', 'PUBLISH'))
    ->withEvent($event)
    ->write();                       // "BEGIN:VCALENDAR\r\n…SUMMARY:Viewing\; bring ID\nGround floor\r\n…"

$feed = Calendar::read($bytes, new Limits()->properties(10_000));
foreach ($feed->events() as $event) {
    $event->start();                 // a When: a day, a moment in UTC, a zoned or a floating time
    $event->status();                // Status::Cancelled takes no time
}
```

- `Calendar::read` reads the bytes of one calendar, and `Calendar::readAll`
  a stream of several, within `Limits` of the file's bytes, a line once its
  folds are joined, its components, its properties, its parameter values and
  how deep components nest. A line ends at `\r\n`, `\n` or a lone `\r`, and
  folds are joined before a line is read as UTF-8, so a character a writer
  cut in two reads whole. A line that is no content line, a component left
  open or ended out of turn, and a property outside every component are each
  refused with an `IcalError` that names its `Reason` and its line.
- `Calendar::events()` reads each `VEVENT` into an `Event`: its identity,
  its stamp and version, its start, end or `Duration`, its texts, its
  `Status` and `Transparency`, and every other property as written. The times
  an event is placed by are refused where they cannot be read; any other
  property that is not its type is kept as written.
- `Text::escaped`, `Text::unescaped` and `Text::fold` are what the writer
  uses: a text escaped as RFC 5545 asks, and a line folded at 75 octets of
  UTF-8, never inside a character. A parameter's value is written with RFC
  6868's `^n`, `^'` and `^^`, and quoted where it must be. A name that is not
  letters, digits and `-`, and a raw value with a control character, are
  refused rather than written.
- A dump of a calendar, a component, a property or an event shows names and
  counts, never what a value says.
