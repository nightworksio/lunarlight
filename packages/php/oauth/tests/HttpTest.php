<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Tests;

use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Reason;
use Lunarlight\OAuth\Response;
use Lunarlight\OAuth\Unsigned;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class HttpTest extends TestCase
{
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

    public function testAFailureToSignKeepsTheKindAndNothingTheSignerSaid(): void
    {
        $failure = Failure::unsigned(new RuntimeException('the store at https://user:hunter2@keys.example refused'));
        self::assertSame(['unsigned', null], [$failure->kind, $failure->crypto]);
        self::assertSame('the assertion could not be signed', $failure->getMessage());
        self::assertNull($failure->getPrevious());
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
}
