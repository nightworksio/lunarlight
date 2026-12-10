<?php

declare(strict_types=1);

namespace Lunarlight\Schedule\Tests;

use DateTimeImmutable;
use DateTimeZone;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Schedule\Calendar;
use Lunarlight\Schedule\Cron;
use Lunarlight\Schedule\Field;
use Lunarlight\Schedule\Gap;
use Lunarlight\Schedule\Quiet;
use Lunarlight\Schedule\Reason;
use Lunarlight\Schedule\Schedule;
use Lunarlight\Schedule\ScheduleError;
use Lunarlight\Schedule\Stretch;
use Lunarlight\Schedule\Wall;
use Lunarlight\Schedule\Zone;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ValueError;

final class ScheduleTest extends TestCase
{
    private static function utc(string $written): DateTimeImmutable
    {
        return new DateTimeImmutable($written);
    }

    /** `written` in seconds from 1970. */
    private static function at(string $written): int
    {
        return self::utc($written)->getTimestamp();
    }

    private static function zone(string $name): DateTimeZone
    {
        return new DateTimeZone($name);
    }

    public function testAnExpressionNamesTheMinutesItFiresIn(): void
    {
        $cron = Cron::parse('*/15 9-17 * * 1-5');
        self::assertTrue($cron->names(2025, 3, 3, 9, 45));
        self::assertFalse($cron->names(2025, 3, 3, 18, 0));
        self::assertFalse($cron->names(2025, 3, 2, 9, 45));
        self::assertFalse($cron->names(2025, 3, 3, 9, 44));
        self::assertTrue(Cron::parse('@daily')->names(2025, 3, 3, 0, 0));
        self::assertSame([0], Cron::parse('0 0 * * 7')->values(Field::Weekday));
        self::assertTrue(Cron::parse('0 0 13 * 5')->eitherDay());
        self::assertFalse(Cron::parse('0 0 */2 * 5')->eitherDay());
        self::assertFalse(Cron::parse('0 0 13 * */2')->eitherDay());
    }

    public function testATextPastTheBoundIsRefusedBeforeItIsRead(): void
    {
        $this->expectExceptionObject(new ScheduleError(Reason::TooLong));
        Cron::parse(str_repeat('0,', 520) . '0 * * * *');
    }

    public function testATextAtTheBoundIsRead(): void
    {
        self::assertSame(range(0, 59), Cron::parse(str_pad('* * * * *', Cron::MOST_BYTES))->values(Field::Minute));
    }

    /** @return iterable<string, array{string, Reason, ?Field}> */
    public static function refused(): iterable
    {
        yield 'a number too large for any field' => ['99999999999 * * * *', Reason::OutOfBounds, Field::Minute];
        yield 'a step too large for any field' => ['*/99999999999 * * * *', Reason::Step, Field::Minute];
        yield 'a range from past the field' => ['* * * * 9-1', Reason::OutOfBounds, Field::Weekday];
        yield 'a range to past the field' => ['* * * 1-13 *', Reason::OutOfBounds, Field::Month];
        yield 'a day before the first' => ['* * 0-5 * *', Reason::OutOfBounds, Field::Day];
        yield 'a word after a number' => ['* * * * 1-fri', Reason::Name, Field::Weekday];
        yield 'a last weekday in capitals' => ['* * * * 5L', Reason::Special, Field::Weekday];
        yield 'an end missing' => ['* 1- * * *', Reason::Value, Field::Hour];
        yield 'a start missing' => ['* -1 * * *', Reason::Value, Field::Hour];
    }

    #[DataProvider('refused')]
    public function testEachWayIsRefusedForItsReason(string $text, Reason $reason, ?Field $field): void
    {
        try {
            Cron::parse($text);
            self::fail("{$text} was read");
        } catch (ScheduleError $error) {
            self::assertSame([$reason, $field, $reason->value], [$error->reason, $error->field, $error->kind]);
            self::assertSame($reason->says($field), $error->getMessage());
        }
    }

    public function testEachReasonSaysWhatItMeans(): void
    {
        self::assertSame('the minute field holds a number outside 0 to 59', Reason::OutOfBounds->says(Field::Minute));
        self::assertSame('the day field holds a step that is not 1 to 31', Reason::Step->says(Field::Day));
        self::assertSame('the text is longer than 1024 bytes', Reason::TooLong->says(null));
        self::assertSame('the window starts and ends at the same minute', Reason::NoWidth->says(null));
        $said = array_map(static fn(Reason $reason): string => $reason->says(Field::Month), Reason::cases());
        self::assertCount(\count(Reason::cases()), array_unique($said));
        self::assertSame([1, 12], [Field::Month->low(), Field::Month->high()]);
        self::assertSame([0, 7], [Field::Weekday->low(), Field::Weekday->high()]);
    }

    public function testTheNextTimeIsReadFromTheClock(): void
    {
        $schedule = new Schedule(Cron::parse('@daily'), self::zone('UTC'));
        $next = $schedule->next(new StoppedClock(self::utc('2026-01-15T00:00:00Z')));
        self::assertEquals(self::utc('2026-01-16T00:00:00Z'), $next);
        self::assertSame('UTC', $schedule->zone->getName());
        self::assertSame([0], $schedule->cron->values(Field::Hour));
    }

    public function testTheTimesEndWhereTheWallClockDoes(): void
    {
        $daily = new Schedule(Cron::parse('@daily'), self::zone('UTC'));
        self::assertEquals(self::utc('9999-12-30T00:00:00Z'), $daily->nextAfter(self::utc('9999-12-29T12:00:00Z')));
        self::assertNull($daily->nextAfter(self::utc('9999-12-30T12:00:00Z')));
        self::assertSame([], iterator_to_array($daily->fires(self::utc('9999-12-30T12:00:00Z'))));
        self::assertNull($daily->nextAfter(self::utc('9999-12-31T23:59:00Z')));
        $leap = new Schedule(Cron::parse('0 0 29 2 *'), self::zone('UTC'));
        self::assertNull($leap->nextAfter(self::utc('9997-03-01T00:00:00Z')));
    }

    public function testAZoneThatIsAnOffsetAloneIsRead(): void
    {
        $schedule = new Schedule(Cron::parse('0 4 * * *'), self::zone('+05:30'));
        self::assertEquals(self::utc('2026-01-15T22:30:00Z'), $schedule->nextAfter(self::utc('2026-01-15T00:00:00Z')));
    }

    public function testAWindowReadsAsTwoTimesOfDay(): void
    {
        $window = Quiet::parse('7:05-9:30', self::zone('UTC'));
        self::assertSame([425, 570, 'UTC'], [$window->from, $window->to, $window->zone->getName()]);
        self::assertSame('07:05-09:30', (string) $window);
        self::assertSame('22:00-07:00', (string) Quiet::parse(" 22:00\t-07:00 ", self::zone('UTC')));
    }

    public function testAWindowPastTheBoundIsRefused(): void
    {
        $this->expectExceptionObject(new ScheduleError(Reason::TooLong));
        Quiet::parse('22:00-07:00' . str_repeat(' ', Cron::MOST_BYTES), self::zone('UTC'));
    }

    public function testAWindowHoldsBetweenItsEndsAndSaysWhenItEnds(): void
    {
        $window = Quiet::parse('22:00-07:00', self::zone('UTC'));
        self::assertTrue($window->holds(self::utc('2026-01-15T23:00:00Z')));
        self::assertTrue($window->holds(self::utc('2026-01-15T06:59:59.5Z')));
        self::assertFalse($window->holds(self::utc('2026-01-15T07:00:00Z')));
        self::assertEquals(self::utc('2026-01-16T07:00:00Z'), $window->ends(self::utc('2026-01-15T23:00:00Z')));
        self::assertNull($window->ends(self::utc('2026-01-15T12:00:00Z')));
        self::assertTrue($window->holdsNow(new StoppedClock(self::utc('2026-01-15T23:00:00Z'))));
        self::assertFalse($window->holdsNow(new StoppedClock(self::utc('2026-01-15T12:00:00Z'))));
        $stretch = new Stretch(self::utc('2026-01-15T22:00:00Z'), self::utc('2026-01-16T07:00:00Z'));
        self::assertEquals($stretch, $window->stretch(self::utc('2026-01-15T22:00:00Z')));
        self::assertFalse($stretch->holds(self::utc('2026-01-15T21:59:59.9Z')));
        self::assertTrue($stretch->holds($stretch->start));
        self::assertFalse($stretch->holds($stretch->end));
    }

    public function testThereIsNoStretchPastTheYear9999(): void
    {
        $window = Quiet::parse('22:00-07:00', self::zone('UTC'));
        self::assertNull($window->stretch(self::utc('9999-12-30T08:00:00Z')));
        self::assertFalse($window->holds(self::utc('9999-12-30T08:00:00Z')));
        // Three days on from the 29th is past the calendar, and the stretch of the 29th is still found.
        $late = Quiet::parse('00:00-07:00', self::zone('UTC'))->stretch(self::utc('9999-12-29T03:00:00Z'));
        self::assertEquals(self::utc('9999-12-29T00:00:00Z'), $late?->start);
    }

    public function testTheCalendarCountsDaysBothWaysAcrossEveryCentury(): void
    {
        $dates = [
            [1970, 1, 1, 0], [2000, 3, 1, 11_017], [1969, 12, 31, -1], [-1, 12, 31, -719_529],
            [-9999, 1, 1, -4_371_587],
        ];
        foreach ($dates as [$year, $month, $day, $days]) {
            self::assertSame($days, Calendar::days($year, $month, $day), "{$year}-{$month}-{$day}");
            self::assertSame([$year, $month, $day], Calendar::civil($days));
        }
        self::assertSame(4, Calendar::weekday(1970, 1, 1));
        self::assertSame(0, Calendar::weekday(2032, 2, 29));
        self::assertSame(1, Calendar::weekday(-9999, 1, 1));
        self::assertSame([29, 28, 28, 29], [
            Calendar::daysIn(2000, 2), Calendar::daysIn(2100, 2), Calendar::daysIn(2027, 2), Calendar::daysIn(2028, 2),
        ]);
        self::assertSame([30, 31], [Calendar::daysIn(2026, 4), Calendar::daysIn(2026, 12)]);
    }

    public function testAWallClockStaysInTheYearsItIsReadIn(): void
    {
        self::assertNull(new Wall(9999, 12, 31, 23, 59)->nextMinute());
        self::assertNull(new Wall(-9999, 1, 1)->plusDays(-1));
        self::assertEquals(new Wall(2026, 3, 1, 4, 5, 6), new Wall(2026, 2, 28, 4, 5, 6)->plusDays(1));
        self::assertEquals(new Wall(2026, 2, 28, 4, 6), new Wall(2026, 2, 28, 4, 5, 6)->nextMinute());
        self::assertNull(Zone::instant(self::zone('UTC'), new Wall(-9999, 1, 2, 1, 59, 58), Gap::Jump));
        self::assertSame(
            -377_705_023_201,
            Zone::instant(self::zone('UTC'), new Wall(-9999, 1, 2, 1, 59, 59), Gap::Shift),
        );
        self::assertNull(Wall::of(self::zone('UTC'), self::utc('@253402300800')));
        $window = Quiet::parse('22:00-07:00', self::zone('UTC'));
        self::assertNull($window->stretch(self::utc('@253402300800')));
    }

    public function testAWallClockIsATimeTheCalendarHas(): void
    {
        $summer = Wall::of(self::zone('Europe/Amsterdam'), self::utc('2026-06-01T12:34:56.9Z'));
        self::assertEquals(new Wall(2026, 6, 1, 14, 34, 56), $summer);
        $refused = [
            [-10_000, 1, 1, 0, 0, 0], [10_000, 1, 1, 0, 0, 0], [2026, 0, 1, 0, 0, 0], [2026, 13, 1, 0, 0, 0],
            [2026, 1, 0, 0, 0, 0], [2026, 2, 29, 0, 0, 0], [2026, 1, 1, -1, 0, 0], [2026, 1, 1, 24, 0, 0],
            [2026, 1, 1, 0, -1, 0], [2026, 1, 1, 0, 60, 0], [2026, 1, 1, 0, 0, -1], [2026, 1, 1, 0, 0, 60],
        ];
        foreach ($refused as $parts) {
            try {
                new Wall(...$parts);
                self::fail(implode(' ', $parts) . ' was taken');
            } catch (ValueError $error) {
                $written = vsprintf('%d-%d-%d %d:%d:%d', $parts);
                self::assertSame("{$written} is no time on a wall clock", $error->getMessage());
            }
        }
        self::assertSame(9999, new Wall(9999, 12, 31, 23, 59, 59)->year);
        self::assertSame(-9999, new Wall(-9999, 1, 1)->year);
        self::assertSame(29, new Wall(2028, 2, 29)->day);
    }

    /** RFC 5545 reads a skipped time with the offset from before the gap: half past two is half past three. */
    public function testATimeTheClocksSkipShiftsByTheGapOrHappensAtTheJump(): void
    {
        $amsterdam = self::zone('Europe/Amsterdam');
        $skipped = new Wall(2026, 3, 29, 2, 30, 15);
        self::assertSame(self::at('2026-03-29T01:30:15Z'), Zone::instant($amsterdam, $skipped, Gap::Shift));
        self::assertSame(self::at('2026-03-29T01:00:00Z'), Zone::instant($amsterdam, $skipped, Gap::Jump));
        $repeated = new Wall(2026, 10, 25, 2, 30);
        self::assertSame(self::at('2026-10-25T00:30:00Z'), Zone::instant($amsterdam, $repeated, Gap::Shift));
        self::assertSame(self::at('2026-10-25T00:30:00Z'), Zone::instant($amsterdam, $repeated, Gap::Jump));
        $offset = self::zone('+05:30');
        $morning = new Wall(2026, 1, 16, 4);
        self::assertSame(self::at('2026-01-15T22:30:00Z'), Zone::instant($offset, $morning, Gap::Shift));
    }
}
