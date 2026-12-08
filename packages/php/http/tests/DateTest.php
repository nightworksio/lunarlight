<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use DateTimeImmutable;
use DateTimeZone;
use Lunarlight\Http\HttpDate;
use Lunarlight\Http\Timestamp;
use PHPUnit\Framework\TestCase;

/**
 * The calendar a timestamp and an HTTP date are counted in, held to PHP's own, and what each of
 * the two forms takes at its edges.
 */
final class DateTest extends TestCase
{
    private const array MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

    /** The seconds since 1970 at the start of the day, as PHP's calendar counts them. */
    private static function midnight(int $year, int $month, int $day): int
    {
        return new DateTimeImmutable('@0')->setTimezone(
            new DateTimeZone('UTC'),
        )->setDate($year, $month, $day)->getTimestamp();
    }

    private static function written(int $year, int $month, int $day): string
    {
        $year = $year < 0 ? \sprintf('-%06d', -$year) : \sprintf('%04d', $year);

        return \sprintf('%s-%02d-%02dT00:00:00Z', $year, $month, $day);
    }

    public function testEveryMonthEndsOnItsLastDay(): void
    {
        // A year of no leap, one of a leap, a century of none and one of a leap.
        foreach ([2023, 2024, 1900, 2000] as $year) {
            foreach (self::MONTHS as $index => $name) {
                $month = $index + 1;
                $last = (int) new DateTimeImmutable(\sprintf('%04d-%02d-01', $year, $month))->format('t');
                $case = "{$year}-{$month}";
                self::assertSame(
                    [self::midnight($year, $month, $last), 0],
                    Timestamp::parse(self::written($year, $month, $last)),
                    $case,
                );
                self::assertNull(Timestamp::parse(self::written($year, $month, $last + 1)), $case);
                self::assertSame(
                    self::midnight($year, $month, $last),
                    HttpDate::seconds("{$last} {$name} {$year} 00:00:00 GMT"),
                    $case,
                );
                self::assertNull(HttpDate::seconds(($last + 1) . " {$name} {$year} 00:00:00 GMT"), $case);
            }
        }
    }

    public function testTheDaysAreCountedAcrossEveryEraAsPhpCountsThem(): void
    {
        $dates = [
            [0, 1, 1], [0, 2, 29], [0, 3, 1], [1, 1, 1], [-1, 12, 31], [-1, 3, 1], [-399, 3, 1], [-400, 2, 29],
            [-401, 3, 1], [1600, 3, 1], [2100, 3, 1], [2101, 1, 1], [2101, 3, 1], [2199, 12, 31], [2400, 2, 29],
        ];
        foreach ($dates as [$year, $month, $day]) {
            self::assertSame(
                [self::midnight($year, $month, $day), 0],
                Timestamp::parse(self::written($year, $month, $day)),
                self::written($year, $month, $day),
            );
        }
    }

    public function testATimestampsOffsetAndItsZoneAreHeldToAnHourAndItsMinutes(): void
    {
        self::assertSame([1_767_225_600 - 5_940, 0], Timestamp::parse('2026-01-01T00:00:00+01:39'));
        self::assertNull(Timestamp::parse('2026-01-01T00:00:00+01:60'));
        self::assertNull(Timestamp::parse('2026-01-01T00:00:00+0060'));
        foreach (['[+01:59]', '[+0159]', '[!-25]'] as $zone) {
            self::assertSame([1_767_225_600, 0], Timestamp::parse("2026-01-01T00:00:00Z{$zone}"), $zone);
        }
        foreach (['[+01:60]', '[+0160]', '[+26]', '[1abc]', '[+01][+01]'] as $zone) {
            self::assertNull(Timestamp::parse("2026-01-01T00:00:00Z{$zone}"), $zone);
        }
    }

    public function testAnHttpDateIsReadWhereEachOfItsPartsIsWrittenAndNowhereElse(): void
    {
        $at = 784_111_777;
        foreach ([
            'Sun,16 Nov 1994 08:49:37 GMT' => $at + 10 * 86_400,
            'Sun, 06 Nov 1994 08:49:60 GMT' => $at + 22,
            'Sun, 06 Nov 1994 08:49:37 GMT ()' => $at,
            "Sun, 06 Nov 1994 08:49:37 GMT (a comment)\n" => $at,
            'Sun, 06 Nov 1994 08:49:37 -0130' => $at + 5_400,
            'Sun, 06 Nov 1994 08:49:37 a' => $at,
            'Sun, 06 Nov 1994 08:49:37 abcd' => $at,
        ] as $text => $seconds) {
            self::assertSame($seconds, HttpDate::seconds($text), $text);
        }
        foreach ([
            'Sun, 06 Nov 1994 0849 GMT', 'Sun, 06 Nov 1994 08:49 37 GMT', 'Sun, 06 Nov 1994 08:49:37 GMT x)',
            'Sun, 06 Nov 1994 08:49:37 GMT ())', 'Sun, 06 Nov 1994 08:49:37 +0160', 'Sun, 06 Nov 1994 08:49:37 +2600',
            'Sun, 06 Nov 1994 08:49:37 j', 'Sun, 06 Nov 1994 08:49:37 ab',
        ] as $text) {
            self::assertNull(HttpDate::seconds($text), $text);
        }
    }
}
