<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use Lunarlight\Gateway\Internal\Answer;
use Lunarlight\Http\Response;
use PHPUnit\Framework\TestCase;

final class HttpTest extends TestCase
{
    public function testTheBodyIsReadWhereItIsUtf8(): void
    {
        self::assertSame('é', Answer::body(new Response(200, [], 'é')));
        self::assertNull(Answer::body(new Response(200, [], "\xff")));
        self::assertNull(Answer::body(new Response(200, [], null)));
    }

    public function testItAsksToWaitTheSecondsItNamesInMicroseconds(): void
    {
        $wait = static fn(?string $after): ?int => Answer::retryAfter(
            new Response(429, $after === null ? [] : [['Retry-After', $after]], ''),
        );
        self::assertNull($wait(null));
        self::assertSame(120_000_000, $wait(" 120\u{a0}"));
        self::assertSame(1_500_000, $wait('1.5'));
        self::assertSame(30_000_000, $wait("\t30 "));
        self::assertNull($wait('18446744073709551615'));
        self::assertSame(253_402_207_200_999_999, $wait('18446744073709550000'));
        self::assertNull($wait(str_repeat('1', 65)));
        self::assertNull($wait('-1'));
        self::assertNull($wait('1e3'));
        self::assertNull($wait("\xff"));
    }

    public function testItAsksToWaitUntilTheDateItNamesFromItsOwn(): void
    {
        $date = ['Date', 'Sun, 06 Nov 1994 08:49:37 GMT'];
        $wait = static fn(string $after, bool $dated = true): ?int => Answer::retryAfter(
            new Response(503, [['Retry-After', $after], ...($dated ? [$date] : [])], ''),
        );
        self::assertSame(120_000_000, $wait('Sun, 06 Nov 1994 08:51:37 GMT'));
        self::assertSame(0, $wait('Sun, 06 Nov 1994 08:49:37 GMT'));
        self::assertNull($wait('Sun, 06 Nov 1994 08:48:37 GMT'));
        self::assertNull($wait('Sun, 06 Nov 1994 08:51:37 GMT', false));
        self::assertNull($wait('soon'));
    }
}
