<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\HttpError;
use Lunarlight\Http\Unanswered;
use PHPUnit\Framework\TestCase;

final class UnansweredTest extends TestCase
{
    public function testEachWayToGoUnansweredReadsAsASentence(): void
    {
        $said = array_map(
            static fn(Unanswered $kind): string => (new HttpError($kind, 'https://api.example/', 'why'))->getMessage(),
            Unanswered::cases(),
        );
        self::assertSame([
            'https://api.example/ may not be reached: why',
            'https://api.example/ could not be reached: why',
            'https://api.example/ broke off before it answered: why',
            'https://api.example/ did not answer in time: why',
        ], $said);
    }

    public function testAnErrorTriedAgainKeepsWhatItSaidAndWithholdsAPassword(): void
    {
        $error = new HttpError(Unanswered::TimedOut, 'https://user:hunter2@api.example/', 'no answer');
        self::assertStringNotContainsString('hunter2', $error->getMessage() . $error->url);
        $again = $error->after(3);
        self::assertSame(
            [Unanswered::TimedOut, 'timed_out', $error->url, 'no answer', 3, true],
            [$again->unanswered, $again->kind, $again->url, $again->reason, $again->attempts, $again->connected()],
        );
        self::assertSame(1, $error->attempts);
    }
}
