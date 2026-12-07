<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Tests;

use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Reason;
use Lunarlight\OAuth\Unsigned;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class FailureTest extends TestCase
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
}
