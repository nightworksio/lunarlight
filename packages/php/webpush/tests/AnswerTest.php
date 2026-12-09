<?php

declare(strict_types=1);

namespace Lunarlight\WebPush\Tests;

use Lunarlight\Http\Response;
use Lunarlight\WebPush\Answer;
use Lunarlight\WebPush\AnswerKind;
use PHPUnit\Framework\TestCase;

final class AnswerTest extends TestCase
{
    /** @param list<array{string, string}> $headers */
    private static function answered(int $status, array $headers = []): Answer
    {
        return Answer::read(new Response($status, $headers, null));
    }

    public function testAPushTakenIsCreated(): void
    {
        foreach ([200, 201, 202, 204, 299] as $status) {
            $answer = self::answered($status, [['Retry-After', '5']]);
            self::assertSame(AnswerKind::Created, $answer->kind);
            self::assertSame($status, $answer->status);
            self::assertNull($answer->retryAfter);
            self::assertFalse($answer->isGone());
        }
    }

    public function testASubscriptionThatIsNoMoreIsGone(): void
    {
        foreach ([404, 410] as $status) {
            self::assertTrue(self::answered($status)->isGone());
            self::assertSame(AnswerKind::Gone, self::answered($status)->kind);
        }
    }

    public function testEachStatusAPushServiceAnswersIsRead(): void
    {
        foreach ([
            199 => AnswerKind::Other,
            300 => AnswerKind::Other,
            400 => AnswerKind::Other,
            401 => AnswerKind::Unauthorized,
            403 => AnswerKind::Unauthorized,
            405 => AnswerKind::Other,
            411 => AnswerKind::Other,
            413 => AnswerKind::TooLarge,
            429 => AnswerKind::RateLimited,
            500 => AnswerKind::Other,
            503 => AnswerKind::Other,
        ] as $status => $kind) {
            self::assertSame($kind, self::answered($status, [['Retry-After', '9']])->kind, (string) $status);
        }
        self::assertNull(self::answered(413, [['Retry-After', '9']])->retryAfter);
        self::assertNull(self::answered(403, [['Retry-After', '9']])->retryAfter);
        self::assertNull(self::answered(410, [['Retry-After', '9']])->retryAfter);
    }

    public function testARateLimitAndAFailureSayHowLongToWait(): void
    {
        self::assertSame(30.0, self::answered(429, [['retry-after', '30']])->retryAfter);
        self::assertNull(self::answered(429)->retryAfter);
        self::assertSame(120.0, self::answered(503, [['Retry-After', '120']])->retryAfter);
        self::assertNull(self::answered(503, [['Retry-After', 'soon']])->retryAfter);
    }

    public function testEachAnswerHasItsName(): void
    {
        self::assertSame(
            ['created', 'gone', 'too_large', 'rate_limited', 'unauthorized', 'other'],
            array_map(static fn(AnswerKind $kind): string => $kind->value, AnswerKind::cases()),
        );
        self::assertSame('rate_limited', self::answered(429)->name());
    }
}
