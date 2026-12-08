<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Tests;

use DateTimeImmutable;
use Lunarlight\ActivityPub\Internal\Date;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * A request's `Date` read as RFC 2822 writes one, part by part: the space each part may have
 * around it, each number at the edges of its range, and each way a part is not in its form.
 */
final class DateTest extends TestCase
{
    /** `moment`, in milliseconds since 1970. */
    private static function at(string $moment): int
    {
        return new DateTimeImmutable($moment)->getTimestamp() * 1000;
    }

    /** @return iterable<string, array{string, int}> */
    public static function read(): iterable
    {
        $at = self::at('2027-01-15T08:00:00Z');
        yield 'space before it' => [' 15 Jan 2027 08:00 GMT', $at];
        yield 'space before the comma' => ['Fri , 15 Jan 2027 08:00 GMT', $at];
        yield 'space around the colon' => ['15 Jan 2027 08 : 00 GMT', $at];
        yield 'space before the seconds' => ['15 Jan 2027 08:00: 00 GMT', $at];
        yield 'a day of one digit' => ['5 Jan 2027 08:00 GMT', self::at('2027-01-05T08:00:00Z')];
        yield 'the first day' => ['01 Jan 2027 08:00 GMT', self::at('2027-01-01T08:00:00Z')];
        yield 'the last day of a month' => ['31 Jan 2027 08:00 GMT', self::at('2027-01-31T08:00:00Z')];
        yield 'a year of two digits, 00' => ['15 Jan 00 08:00 GMT', self::at('2000-01-15T08:00:00Z')];
        yield 'a year of two digits, 49' => ['15 Jan 49 08:00 GMT', self::at('2049-01-15T08:00:00Z')];
        yield 'a year of two digits, 50' => ['15 Jan 50 08:00 GMT', self::at('1950-01-15T08:00:00Z')];
        yield 'a year of three digits under 50' => ['15 Jan 049 08:00 GMT', self::at('1949-01-15T08:00:00Z')];
        yield 'the last year' => ['15 Jan 9999 08:00 GMT', self::at('9999-01-15T08:00:00Z')];
        yield 'midnight' => ['15 Jan 2027 00:00 GMT', self::at('2027-01-15T00:00:00Z')];
        yield 'the last minute' => ['15 Jan 2027 23:59 GMT', self::at('2027-01-15T23:59:00Z')];
        yield 'a zone of +0000' => ['15 Jan 2027 08:00 +0000', $at];
        yield 'a zone of +0059' => ['15 Jan 2027 08:59 +0059', $at];
        yield 'a zone of +2500' => ['16 Jan 2027 09:00 +2500', $at];
        yield 'a zone west of UTC' => ['15 Jan 2027 06:30 -0130', $at];
        yield 'a military zone' => ['15 Jan 2027 08:00 a', $at];
        yield 'a zone of five letters' => ['15 Jan 2027 08:00 Abcde', $at];
        yield 'an empty comment' => ['15 Jan 2027 08:00 GMT ()', $at];
        yield 'space after a comment' => ['15 Jan 2027 08:00 GMT (a) ', $at];
    }

    #[DataProvider('read')]
    public function testADateIsRead(string $text, int $at): void
    {
        self::assertSame($at, Date::rfc2822($text));
    }

    /** @return iterable<string, array{string}> */
    public static function unread(): iterable
    {
        yield 'a day of 0' => ['00 Jan 2027 08:00 GMT'];
        yield 'a year of five digits' => ['15 Jan 02027 08:00 GMT'];
        yield 'an hour that is no number' => ['15 Jan 2027 0x:00 GMT'];
        yield 'no colon after the hour' => ['15 Jan 2027 08x00 GMT'];
        yield 'a minute of 60' => ['15 Jan 2027 08:60 GMT'];
        yield 'a second of 61' => ['15 Jan 2027 08:00:61 GMT'];
        yield 'no comma after the weekday' => ['Fri 115 Jan 2027 08:00 GMT'];
        yield 'a zone of three digits' => ['15 Jan 2027 08:00 +010'];
        yield 'a zone of +0060' => ['15 Jan 2027 08:00 +0060'];
        yield 'a zone of six letters' => ['15 Jan 2027 08:00 Abcdef'];
        yield 'a zone of two letters' => ['15 Jan 2027 08:00 ab'];
        yield 'the zone j' => ['15 Jan 2027 08:00 j'];
        yield 'a zone that starts with a digit' => ['15 Jan 2027 08:00 1abc'];
        yield 'a zone that ends with a digit' => ['15 Jan 2027 08:00 abc1'];
        yield 'text after a comment' => ['15 Jan 2027 08:00 GMT (a) x'];
        yield 'a weekday cut short' => ['Fr'];
        yield 'a month cut short' => ['15 Ja'];
    }

    #[DataProvider('unread')]
    public function testWhatIsNoDateIsNotRead(string $text): void
    {
        self::assertNull(Date::rfc2822($text));
    }
}
