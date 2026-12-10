<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

/** Which of the four forms RFC 5545 writes a time in, by the name the vectors give it. */
enum Form: string
{
    /** A whole day: `DTSTART;VALUE=DATE:20261224`. */
    case Date = 'date';
    /** A wall-clock time in whatever zone it is read: `DTSTART:20261224T090000`. */
    case Floating = 'floating';
    /** A moment: `DTSTART:20261224T080000Z`, written to the second. */
    case Utc = 'utc';
    /** A wall-clock time in the zone `TZID` names: `DTSTART;TZID=Europe/Amsterdam:20261224T090000`. */
    case Zoned = 'zoned';
}
