<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Response;
use PHPUnit\Framework\TestCase;

/** The cases of the Rust crate's own tests of a rate limit, answered the same. */
final class RateLimitTest extends TestCase
{
    /** When the responses here were sent: 2026-11-08T22:00:00Z. */
    private const array SENT = ['Date', 'Sun, 08 Nov 2026 22:00:00 GMT'];

    public function testARateLimitIsToldFromARefusedCredential(): void
    {
        self::assertTrue(self::limited(429, []));
        self::assertTrue(self::limited(403, [['Retry-After', '60']]));
        self::assertTrue(self::limited(403, [['X-RateLimit-Remaining', '0']]));
        self::assertTrue(self::limited(403, [['RateLimit-Remaining', '0'], ['RateLimit-Reset', '9']]));
        self::assertFalse(self::limited(403, []));
        self::assertFalse(self::limited(403, [['X-RateLimit-Remaining', '4']]));
        self::assertFalse(self::limited(403, [['Retry-After', 'soon']]));
        self::assertFalse(self::limited(401, [['Retry-After', '60']]));
        self::assertFalse(self::limited(503, [['Retry-After', '60']]));
        self::assertFalse(self::limited(200, [['X-RateLimit-Remaining', '0']]));
    }

    public function testTheRequestsLeftAreTheFirstCountItsFieldsName(): void
    {
        self::assertTrue(self::limited(403, [['X-RateLimit-Remaining', '7'], ['RateLimit-Remaining', '0']]));
        self::assertFalse(self::limited(403, [['X-RateLimit-Remaining', '0'], ['RateLimit-Remaining', '6']]));
        self::assertTrue(self::limited(403, [['RateLimit-Remaining', 'none'], ['X-RateLimit-Remaining', '0']]));
        self::assertTrue(self::limited(403, [['ratelimit-remaining', " 000\t"]]));
        self::assertFalse(
            self::limited(403, [['RateLimit-Remaining', '18446744073709551615'], ['X-RateLimit-Remaining', '0']]),
        );
        self::assertTrue(
            self::limited(403, [['RateLimit-Remaining', '18446744073709551616'], ['X-RateLimit-Remaining', '0']]),
        );
        self::assertTrue(
            self::limited(403, [['RateLimit-Remaining', '184467440737095516150'], ['X-RateLimit-Remaining', '0']]),
        );
        self::assertFalse(
            self::limited(403, [['RateLimit-Remaining', '00018446744073709551615'], ['X-RateLimit-Remaining', '0']]),
        );
        self::assertTrue(
            self::limited(403, [['RateLimit-Remaining', '99999999999999999999'], ['X-RateLimit-Remaining', '0']]),
        );
        self::assertFalse(
            self::limited(403, [['RateLimit-Remaining', '9999999999999999999'], ['X-RateLimit-Remaining', '0']]),
        );
        foreach (['', ' ', '+0', '-0', '0.0', 'ten'] as $unread) {
            self::assertFalse(self::limited(403, [['X-RateLimit-Remaining', $unread]]), $unread);
        }
    }

    public function testARateLimitIsWaitedForAsRetryAfterOrElseTheResetSays(): void
    {
        self::assertSame(60.0, self::wait([['Retry-After', '60'], ['X-RateLimit-Reset-After', '900']]));
        self::assertSame(900.0, self::wait([['Retry-After', 'soon'], ['X-RateLimit-Reset-After', '900']]));
        self::assertSame(3600.0, self::wait([self::SENT, ['x-ratelimit-reset', '1794178800']]));
        self::assertNull(self::wait([['X-RateLimit-Remaining', '0']]));
        self::assertNull(self::wait([]));
    }

    public function testARateLimitResetsAfterTheSecondsItsFieldsName(): void
    {
        self::assertSame(30.0, self::wait([['RateLimit-Reset', '30']]));
        self::assertSame(1.5, self::wait([['X-RateLimit-Reset-After', ' 1.5']]));
        self::assertSame(432.0, self::wait([['x-ratelimit-reset', '432']]));
        self::assertSame(0.0, self::wait([['x-ratelimit-reset', '0.000']]));
        self::assertSame(999_999_999.5, self::wait([['x-ratelimit-reset', '999999999.5']]));
        $longest = str_repeat('0', 63) . '1';
        self::assertSame(1.0, self::wait([['RateLimit-Reset', " {$longest}\t"]]));
        self::assertSame(1.0, self::wait([['X-RateLimit-Reset-After', $longest]]));
        self::assertNull(self::wait([['RateLimit-Reset', "0{$longest}"]]));
        self::assertNull(self::wait([['X-RateLimit-Reset-After', "0{$longest}"]]));
        self::assertNull(self::wait([['X-RateLimit-Reset-After', '1' . str_repeat('0', 40)]]));
        self::assertNull(self::wait([['X-RateLimit-Reset-After', '18446744073709551616']]));
        self::assertNull(self::wait([['X-RateLimit-Reset-After', "5\n"]]));
        foreach (['', ' ', '-1', '+1', '1e3', 'inf', 'NaN', '.5', '5.', '1.2.3', '1 2', '1,5', 'soon'] as $unread) {
            self::assertNull(self::wait([['X-RateLimit-Reset-After', $unread]]), $unread);
        }
    }

    public function testARateLimitResetsAtTheMomentItsFieldNamesByTheResponseDate(): void
    {
        $reset = static fn(string $value): ?float => self::wait([self::SENT, ['X-RateLimit-Reset', $value]]);
        self::assertSame(300.0, $reset('1794175500'));
        self::assertSame(300.5, $reset('1794175500.5'));
        // The fraction a 64-bit float holds of `.001` and `.0001` past the moment, each rounded to
        // the nearest nanosecond, the one up and the other down.
        self::assertSame(999_928 / 1e9, $reset('1794175200.001'));
        self::assertSame(99_897 / 1e9, $reset('1794175200.0001'));
        self::assertNull($reset('1794175199.5'));
        self::assertSame(300.0, self::wait([self::SENT, ['RateLimit-Reset', '1794175500']]));
        self::assertSame(300.0, $reset('Sun, 08 Nov 2026 22:05:00 GMT'));
        self::assertSame(0.0, $reset('1794175200'));
        self::assertNull($reset('1794175199'));
        self::assertNull($reset('1000000000'));
        self::assertNull(self::wait([['X-RateLimit-Reset', '1794175500']]));
        self::assertNull($reset('soon'));
        // Past the year 9999, and past what a signed duration holds.
        self::assertNull($reset('300000000000'));
        self::assertNull($reset('99999999999999999999'));
        self::assertNull($reset('253402207200.9999999999'));
        self::assertSame(253_402_207_200.0 - 1_794_175_200, $reset('253402207200'));
    }

    public function testTheFirstResetThatCanBeReadIsTheOneTaken(): void
    {
        $all = [['X-RateLimit-Reset', '3'], ['X-RateLimit-Reset-After', '2'], ['RateLimit-Reset', '1']];
        self::assertSame(1.0, self::wait($all));
        self::assertSame(2.0, self::wait(\array_slice($all, 0, 2)));
        $unread = [['RateLimit-Reset', 'soon'], ['X-RateLimit-Reset-After', 'later'], ['X-RateLimit-Reset', '3']];
        self::assertSame(3.0, self::wait($unread));
        self::assertNull(self::wait(\array_slice($unread, 0, 2)));
    }

    public function testAResetIsATimestampAsRfc3339AndIso8601WriteIt(): void
    {
        $reset = static fn(string $value): ?float => self::wait([self::SENT, ['RateLimit-Reset', $value]]);
        foreach ([
            '2026-11-08T22:05:00.000Z',
            ' 2026-11-08T23:05:00+01:00 ',
            '2026-11-08t22:05:00z',
            '2026-11-08 22:05Z',
            '20261108T2205Z',
            '20261108T220500Z',
            '2026-11-08T17:05:00-05',
            '2026-11-08T17:05:00-0500',
            '2026-11-08T23:05:00+01:00:00',
            '2026-11-08T23:05:00+010000',
            '+002026-11-08T22:05:00Z',
        ] as $text) {
            self::assertSame(300.0, $reset($text), $text);
        }
        self::assertSame(0.0, $reset('2026-11-08T22Z'));
        self::assertSame(299.0, $reset('2026-11-08T22:04:60Z'));
        self::assertSame(300.5, $reset('20261108T220500,5Z'));
        self::assertEqualsWithDelta(300.123_456_789, $reset('2026-11-08T22:05:00.123456789Z'), 1e-9);
        self::assertSame(299.0, $reset('2026-11-08T22:05:00+00:00:00.5'));
        self::assertSame(300.0, $reset('2026-11-08T22:05:00+00:00:00.4'));
        self::assertSame(300.0, $reset('2026-11-09T00:05:00+02:00'));
        self::assertSame(300.0, $reset('2026-11-09T23:05:00+25:00'));
        self::assertSame(300.0, $reset('2026-11-08T23:04:00+00:59'));
        self::assertSame(300.0, $reset('2026-11-08T22:05:59+00:00:59'));
        self::assertSame(300.0, $reset('2026-11-10T00:04:59+25:59:59'));
        self::assertSame(3540.0, $reset('2026-11-08T22:59:00Z'));
        self::assertSame(1_908_000.0, $reset('2026-12-01T00:00:00Z'));
        self::assertSame(4_500_000.0, $reset('2026-12-31T00:00:00Z'));
        self::assertSame(4_586_400.0, $reset('2027-01-01T00:00:00Z'));
        self::assertNotNull($reset('2028-02-29T00:00:00Z'));
        self::assertSame(
            86_400.0 * 365 + 300,
            self::wait([['Date', 'Sat, 08 Nov 2025 22:00:00 GMT'], ['RateLimit-Reset', '2026-11-08T22:05:00Z']]),
        );
        foreach ([
            '2026-11-08T22:05:00',
            '2026-11-08',
            '2026-11-08T',
            '2026-11-08T24:00:00Z',
            '2026-02-29T22:05:00Z',
            '2026-13-01T22:05:00Z',
            '2026-00-01T22:05:00Z',
            '2026-11-00T22:05:00Z',
            '2026-11-31T22:05:00Z',
            '2026-11-08T22:60Z',
            '2026-11-08T22:05:61Z',
            '2026-1108T22:05Z',
            '202611-08T22:05Z',
            '2026-11-08T22:0500Z',
            '2026-11-08T2205:00Z',
            '2026-11-08T22:05:00.Z',
            '2026-11-08T22:05:00.1234567890Z',
            '2026-11-08T22:05:00+26:00',
            '2026-11-08T22:05:00+25:60',
            '2026-11-08T22:05:00+25:59:60',
            '2026-11-08T22:05:00+25:59:59.5',
            '2026-11-08T22:05:00+01:0000',
            '2026-11-08T22:05:00+01.5',
            '-000000-11-08T22:05:00Z',
            '+010000-11-08T22:05:00Z',
            '9999-12-31T23:59:59Z',
            '2026-11-08T22:05:00Q',
        ] as $text) {
            self::assertNull($reset($text), $text);
        }
    }

    public function testAResetsAnnotationsAreReadAsRfc9557WritesThem(): void
    {
        $reset = static fn(string $value): ?float => self::wait([self::SENT, ['RateLimit-Reset', $value]]);
        foreach ([
            '2026-11-08T22:05:00Z[UTC]',
            '2026-11-08T23:05:00+01:00[Europe/Amsterdam]',
            '2026-11-08T22:05:00Z[u-ca=iso8601]',
            '2026-11-08T22:05:00Z[!UTC][u-ca=iso8601][_x-1=a-B-3]',
            '2026-11-08T22:05:00Z[America/Argentina/ComodRivadavia]',
            '2026-11-08T22:05:00Z[_.+-9]',
            '2026-11-08T22:05:00Z[Z]',
            '2026-11-08T22:05:00Z[foo]',
            '2026-11-08T22:05:00Z[+01:00]',
            '2026-11-08T22:05:00Z[!-0530]',
            '2026-11-08T22:05:00Z[+25:59]',
            '2026-11-08T22:05:00Z[+05]',
            '2026-11-08T22:05:00Z[u-ca=iso8601][foo=bar]',
            '2026-11-08T22:05:00Z[Etc/' . str_repeat('A', 38) . ']',
        ] as $text) {
            self::assertSame(300.0, $reset($text), $text);
        }
        foreach ([
            '2026-11-08T22:05:00Z[Etc/' . str_repeat('A', 39) . ']',
            '2026-11-08T22:05:00Z[!u-ca=iso8601]',
            '2026-11-08T22:05:00Z[UTC][!u-ca=iso8601]',
            '2026-11-08T22:05:00Z[UTC][Europe/Amsterdam]',
            '2026-11-08T22:05:00Z[U-CA=iso8601]',
            '2026-11-08T22:05:00Z[u-ca=]',
            '2026-11-08T22:05:00Z[u-ca=iso-]',
            '2026-11-08T22:05:00Z[u-ca=iso_8601]',
            '2026-11-08T22:05:00Z[UTC][foo]',
            '2026-11-08T22:05:00Z[a/b=c]',
            '2026-11-08T22:05:00Z[UTC',
            '2026-11-08T22:05:00Z[]',
            '2026-11-08T22:05:00Z[!]',
            '2026-11-08T22:05:00Z[1UTC]',
            '2026-11-08T22:05:00Z[Europe/]',
            '2026-11-08T22:05:00Z[Europe//Amsterdam]',
            '2026-11-08T22:05:00Z[+01:00:00]',
            '2026-11-08T22:05:00Z[+0100:00]',
            '2026-11-08T22:05:00Z[+010000]',
            '2026-11-08T22:05:00Z[+26:00]',
            '2026-11-08T22:05:00Z[+01:60]',
            '2026-11-08T22:05:00Z[+01:]',
            '2026-11-08T22:05:00Z[+1]',
            '2026-11-08T22:05:00Z[Z]x',
            "2026-11-08T22:05:00Z[UTC]\n",
            "2026-11-08T22:05:00Z[UTC]\r",
            '2026-11-08T22:05:00Z[é]',
            '2026-11-08T22:05:00[UTC]',
        ] as $text) {
            self::assertNull($reset($text), $text);
        }
    }

    public function testAMomentIsHeldToTheYearsRustHolds(): void
    {
        self::assertSame(
            1.0,
            self::wait([['Date', 'Sat, 01 Jan 0000 00:00:00 GMT'], ['RateLimit-Reset', '+000000-01-01T00:00:01Z']]),
        );
        self::assertNull(
            self::wait([['Date', 'Sat, 01 Jan 0000 00:00:00 GMT'], ['RateLimit-Reset', '-000000-01-01T00:00:01Z']]),
        );
        $at = static fn(string $date, string $value): ?float => self::wait(
            [['Date', $date], ['RateLimit-Reset', $value]],
        );
        self::assertSame(0.0, $at('Thu, 30 Dec 9999 22:00:00 GMT', '9999-12-30T22:00:00Z'));
        self::assertNull($at('Thu, 30 Dec 9999 22:00:00 GMT', '9999-12-30T22:00:01Z'));
        self::assertSame(0.0, $at('Thu, 30 Dec 9999 22:00:00 GMT', '9999-12-31T00:00:01+02:00:00.5'));
    }

    /** @param list<array{string, string}> $headers */
    private static function limited(int $status, array $headers): bool
    {
        return new Response($status, $headers, '')->rateLimited();
    }

    /** @param list<array{string, string}> $headers */
    private static function wait(array $headers): ?float
    {
        return new Response(429, $headers, '')->rateLimitWait();
    }
}
