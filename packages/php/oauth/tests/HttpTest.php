<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Tests;

use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Internal\HttpDate;
use Lunarlight\OAuth\Reason;
use Lunarlight\OAuth\Response;
use Lunarlight\OAuth\Unsigned;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class HttpTest extends TestCase
{
    private const int BASE = 784_111_777;

    public function testAFailureSaysItsReasonAndWhatItNames(): void
    {
        self::assertSame('the service refused', new Failure(Reason::Refused)->getMessage());
        self::assertSame(
            'the service refused: invalid_grant (7), status 400',
            new Failure(Reason::Refused, 400, 'invalid_grant', 7)->getMessage(),
        );
        self::assertSame('the service refused: 0', new Failure(Reason::Refused, number: 0)->getMessage());
        self::assertSame(
            'the service asked to be asked again later, status 429, for 1s',
            new Failure(Reason::Busy, 429, retryAfter: 1.5)->getMessage(),
        );
        $failure = new Failure(Reason::Malformed);
        self::assertSame(['malformed', Reason::Malformed], [$failure->kind, $failure->reason]);
        foreach (Reason::cases() as $reason) {
            self::assertNotSame('', $reason->says());
        }
    }

    public function testAFailureToSignKeepsTheKindAndNoCredential(): void
    {
        $failure = Failure::unsigned(new RuntimeException('the store at https://user:hunter2@keys.example refused'));
        self::assertSame(['unsigned', null], [$failure->kind, $failure->crypto]);
        self::assertStringNotContainsString('hunter2', $failure->getMessage());
        self::assertStringStartsWith('the assertion could not be signed: RuntimeException: ', $failure->getMessage());
        self::assertSame('refused', Failure::unsigned(Unsigned::refused())->crypto);
    }

    public function testAHeaderIsNamedInAnyCaseAndTheFirstIsRead(): void
    {
        $response = new Response(429, [['Retry-After', '1'], ['retry-after', '2']], null);
        self::assertSame('1', $response->header('RETRY-after'));
        self::assertNull($response->header('date'));
        self::assertSame(['status' => 429, 'headers' => 2, 'body' => 'longer than was read'], $response->__debugInfo());
        self::assertSame('3 bytes', new Response(200, [], 'abc')->__debugInfo()['body']);
    }

    public function testItAsksToWaitTheSecondsItNames(): void
    {
        $wait = static fn(?string $after): ?float => new Response(429, $after === null ? [] : [['Retry-After', $after]], '')->retryAfter();
        self::assertNull($wait(null));
        self::assertSame(120.0, $wait(" 120\u{a0}"));
        self::assertSame(1.5, $wait('1.5'));
        self::assertNull($wait('18446744073709551615'));
        self::assertSame(18_446_744_073_709_550_000.0, $wait('18446744073709550000'));
        self::assertNull($wait(str_repeat('1', 65)));
        self::assertNull($wait('-1'));
        self::assertNull($wait('1e3'));
        self::assertNull($wait("\xff"));
    }

    public function testItAsksToWaitUntilTheDateItNamesFromItsOwn(): void
    {
        $date = ['Date', 'Sun, 06 Nov 1994 08:49:37 GMT'];
        $wait = static fn(string $after, bool $dated = true): ?float => new Response(503, [['Retry-After', $after], ...($dated ? [$date] : [])], '')->retryAfter();
        self::assertSame(120.0, $wait('Sun, 06 Nov 1994 08:51:37 GMT'));
        self::assertSame(0.0, $wait('Sun, 06 Nov 1994 08:49:37 GMT'));
        self::assertNull($wait('Sun, 06 Nov 1994 08:48:37 GMT'));
        self::assertNull($wait('Sun, 06 Nov 1994 08:51:37 GMT', false));
        self::assertNull($wait('soon'));
    }

    /** @return iterable<string, array{string, ?int}> */
    public static function dates(): iterable
    {
        yield 'the form a sender writes' => ['Sun, 06 Nov 1994 08:49:37 GMT', self::BASE];
        yield 'space around it' => [" \tSun,06 Nov 1994 08:49:37 GMT\t ", self::BASE];
        yield 'another weekday' => ['Mon, 06 Nov 1994 08:49:37 GMT', self::BASE];
        yield 'one digit, no weekday' => ['6 Nov 1994 08:49:37 GMT', self::BASE];
        yield 'any case, space around colons' => ['06 NOV 1994 08 : 49 : 37 gmt', self::BASE];
        yield 'no seconds' => ['06 Nov 1994 08:49 GMT', self::BASE - 37];
        yield 'an offset east' => ['06 Nov 1994 09:49:37 +0100', self::BASE];
        yield 'an offset west' => ['06 Nov 1994 07:49:37 -0100', self::BASE];
        yield 'the largest offset' => ['06 Nov 1994 08:49:37 +2559', self::BASE - 25 * 3600 - 59 * 60];
        yield 'an obsolete zone' => ['06 Nov 1994 03:49:37 EST', self::BASE];
        yield 'Z' => ['06 Nov 1994 08:49:37 Z', self::BASE];
        yield 'a military zone' => ['06 Nov 1994 08:49:37 A', self::BASE];
        yield 'a zone not known' => ['06 Nov 1994 08:49:37 CEST', self::BASE];
        yield 'two digits of a year' => ['06 Nov 94 08:49:37 GMT', self::BASE];
        yield 'two digits up to 2049' => ['06 Nov 49 08:49:37 GMT', 2_519_801_377];
        yield 'three digits' => ['06 Nov 100 08:49:37 GMT', 973_500_577];
        yield 'a leap second' => ['06 Nov 1994 08:49:60 GMT', self::BASE + 22];
        yield 'a comment' => ['06 Nov 1994 08:49:37 GMT (the comment (nested \) one))  ', self::BASE];
        yield '1970' => ['01 Jan 1970 00:00:00 GMT', 0];
        yield 'the last second' => ['30 Dec 9999 21:59:59 GMT', 253_402_207_199];
        yield 'a leap day' => ['29 Feb 2000 00:00:00 GMT', 951_782_400];
        yield 'another leap day' => ['29 Feb 2004 00:00:00 GMT', 1_078_012_800];
        yield 'the year 0' => ['01 Jan 0000 00:00:00 GMT', -62_167_219_200];
        yield 'too long' => ['Sun, 06 Nov 1994 08:49:37 GMT' . str_repeat(' ', 40) . '(x)', null];
        yield 'a weekday spelt out' => ['Sunday, 06 Nov 1994 08:49:37 GMT', null];
        yield 'two commas' => ['Sun, 06 Nov 1994, 08:49:37 GMT', null];
        yield 'a weekday without a comma' => ['Sun 06 Nov 1994 08:49:37 GMT', null];
        yield 'a word after it' => ['06 Nov 1994 08:49:37 GMT x', null];
        yield 'an open comment' => ['06 Nov 1994 08:49:37 GMT (open', null];
        yield 'two comments' => ['06 Nov 1994 08:49:37 GMT (one) (two)', null];
        yield 'a word after a comment' => ['06 Nov 1994 08:49:37 GMT (one) x', null];
        yield 'no month' => ['06 Nox 1994 08:49:37 GMT', null];
        yield 'a day past the month' => ['31 Nov 1994 08:49:37 GMT', null];
        yield 'day 0' => ['00 Nov 1994 08:49:37 GMT', null];
        yield 'no leap day in 1900' => ['29 Feb 1900 08:49:37 GMT', null];
        yield 'no leap day in 1993' => ['29 Feb 1993 08:49:37 GMT', null];
        yield 'hour 24' => ['06 Nov 1994 24:49:37 GMT', null];
        yield 'minute 60' => ['06 Nov 1994 08:60:37 GMT', null];
        yield 'second 61' => ['06 Nov 1994 08:49:61 GMT', null];
        yield 'an offset of 26 hours' => ['06 Nov 1994 08:49:37 +2600', null];
        yield 'an offset of 60 minutes' => ['06 Nov 1994 08:49:37 +0060', null];
        yield 'the military J' => ['06 Nov 1994 08:49:37 J', null];
        yield 'two letters' => ['06 Nov 1994 08:49:37 GM', null];
        yield 'a short offset' => ['06 Nov 1994 08:49:37 +01', null];
        yield 'past the last second' => ['30 Dec 9999 21:59:59 -0100', null];
        yield 'one second past it' => ['30 Dec 9999 22:00:00 GMT', null];
    }

    #[DataProvider('dates')]
    public function testAnHttpDateIsReadAsRustReadsIt(string $text, ?int $seconds): void
    {
        self::assertSame($seconds, HttpDate::seconds($text));
    }
}
