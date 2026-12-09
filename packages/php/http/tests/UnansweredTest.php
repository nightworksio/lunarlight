<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\HttpError;
use Lunarlight\Http\Unanswered;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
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

    public function testAUrlHeldAsASecretTextIsShownWithoutItsSecretsInTheUrlAndInTheReason(): void
    {
        $token = '123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw';
        $url = SecretText::of('https://api.telegram.org/bot')->thenSecret(Secret::of($token))->then('/getMe');
        $error = new HttpError(Unanswered::TimedOut, $url, "GET {$url->expose()} timed out");
        self::assertSame('https://api.telegram.org/bot[REDACTED]/getMe', $error->url);
        self::assertStringNotContainsString($token, $error->getMessage());
        self::assertSame('GET https://api.telegram.org/bot[REDACTED]/getMe timed out', $error->reason);
        $nested = SecretText::of('https://a.example/')->thenSecret(Secret::of('ab'))->then('/')
            ->thenSecret(Secret::of('abcd'))->thenSecret(Secret::of(''));
        $error = new HttpError(Unanswered::Broken, $nested, 'abcd and ab');
        self::assertSame('[REDACTED] and [REDACTED]', $error->reason);
        // A secret is shown by no name, which would read as announcing the segment after it.
        $named = SecretText::of('https://api.example/v1/')->thenSecret(Secret::named('API_TOKEN', 'abc123'))
            ->then('/items');
        self::assertSame(
            'https://api.example/v1/[REDACTED]/items',
            new HttpError(Unanswered::Broken, $named, 'reset')->url,
        );
    }
}
