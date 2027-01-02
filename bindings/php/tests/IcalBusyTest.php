<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Ical\Calendar;
use Lunarlight\Ical\Window;
use PHPUnit\Framework\TestCase;

/** When a stretch of time starts and ends, as a date and as the nanoseconds from 1970 alike. */
final class IcalBusyTest extends TestCase
{
    public function testAStretchIsSaidInNanosecondsAsItIsInDates(): void
    {
        $lines = ['BEGIN:VCALENDAR', 'VERSION:2.0', 'PRODID:-//example//notes//EN', 'BEGIN:VEVENT', 'UID:1@x',
            'DTSTAMP:20260101T000000Z', 'DTSTART:20260701T100000Z', 'DTEND:20260701T113000Z', 'END:VEVENT',
            'END:VCALENDAR', ''];
        $calendar = Calendar::read(implode("\r\n", $lines));
        $day = new Window(new DateTimeImmutable('2026-07-01T00:00:00Z'), new DateTimeImmutable('2026-07-02T00:00:00Z'));
        [$period] = $calendar->busy($day)->periods();
        self::assertSame(
            [1_782_900_000_000_000_000, 1_782_905_400_000_000_000],
            [$period->fromNanoseconds, $period->untilNanoseconds],
        );
        self::assertSame([1_782_900_000, 1_782_905_400], [
            $period->from->getTimestamp(),
            $period->until->getTimestamp(),
        ]);
    }
}
