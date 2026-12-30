<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Crypto;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Refusing;
use Lunarlight\WebPush;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\WebPush\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class WebPushNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'an endpoint that is no URL' => [static fn(): mixed => WebPush\Endpoint::of(self::SECRET)],
            'an endpoint of another scheme' => [
                static fn(): mixed => WebPush\Endpoint::of('http://push.example.net/' . self::SECRET),
            ],
            'a subscription that is no JSON' => [static fn(): mixed => WebPush\Subscription::fromJson(self::SECRET)],
            'a subscription whose secret is no base64url' => [
                static fn(): mixed => WebPush\Subscription::fromBase64url(
                    'https://push.example.net/push/' . self::SECRET,
                    'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4',
                    new Secret(self::SECRET . '!', 'auth'),
                ),
            ],
            'a payload too long to push' => [
                static fn(): mixed => new WebPush\Sender(
                    Crypto\VapidKey::of(Crypto\PrivateKey::drawn(Crypto\KeyKind::EcP256)),
                    Crypto\Subject::of('mailto:push@example.com'),
                )->request(
                    WebPush\Subscription::fromBase64url(
                        'https://push.example.net/push/' . self::SECRET,
                        'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4',
                        new Secret('BTBZMqHH6r4Tts7J_aSIgg', 'auth'),
                    ),
                    WebPush\Message::of(str_repeat(self::SECRET, 400), 60),
                ),
            ],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }
}
