<?php

declare(strict_types=1);

namespace Lunarlight\WebPush\Tests;

use Lunarlight\Crypto\KeyError;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Tables;
use Lunarlight\WebPush\Endpoint;
use Lunarlight\WebPush\Kind;
use Lunarlight\WebPush\Subscription;
use Lunarlight\WebPush\WebPushError;
use PHPUnit\Framework\TestCase;

final class SubscriptionTest extends TestCase
{
    private const string ENDPOINT = 'https://push.example.net/push/JzLQ3raZJfFBR0aqvOMsLrt54w4rJUsV';

    private const string P256DH
        = 'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4';

    private const string AUTH = 'BTBZMqHH6r4Tts7J_aSIgg';

    private static function refused(string $json): WebPushError
    {
        try {
            Subscription::fromJson($json);
        } catch (WebPushError $error) {
            return $error;
        }
        self::fail($json);
    }

    public function testTheBoundsAreTheCrates(): void
    {
        self::assertSame(Subscription::MOST_BYTES, Tables::of('webpush')['MOST_SUBSCRIPTION_BYTES'] ?? null);
    }

    public function testASubscriptionIsItsEndpointAndItsKeys(): void
    {
        $read = Subscription::fromBase64Url(self::ENDPOINT, self::P256DH, Secret::named('auth', self::AUTH));
        self::assertSame(self::ENDPOINT, $read->endpoint->expose());
        self::assertSame(self::P256DH, $read->keys->public->base64url());
        self::assertSame('auth', $read->keys->auth->name());
        $made = new Subscription(Endpoint::of(self::ENDPOINT), $read->keys);
        self::assertSame($read->keys, $made->keys);
        self::assertNull(Subscription::fromBase64Url(self::ENDPOINT, self::P256DH, Secret::of(self::AUTH))
            ->keys->auth->name());
    }

    public function testAKeyWrittenWithItsPaddingIsTheSameKey(): void
    {
        $read = Subscription::fromBase64Url(self::ENDPOINT, self::P256DH . '=', Secret::of(self::AUTH . '=='));
        self::assertSame(self::P256DH, $read->keys->public->base64url());
    }

    public function testTheEndpointIsReadBeforeTheKeys(): void
    {
        try {
            Subscription::fromBase64Url('http://push.example.net/push', 'no key', Secret::of('no secret'));
            self::fail('it was read');
        } catch (WebPushError $error) {
            self::assertSame(Kind::Endpoint, $error->reason);
        }
        foreach ([['no key', self::AUTH], [self::P256DH, 'AAAA']] as [$p256dh, $auth]) {
            try {
                Subscription::fromBase64Url(self::ENDPOINT, $p256dh, Secret::named('auth', $auth));
                self::fail($p256dh);
            } catch (WebPushError $error) {
                self::assertSame(Kind::Keys, $error->reason);
                self::assertInstanceOf(KeyError::class, $error->key);
                self::assertSame($error->key, $error->getPrevious());
            }
        }
    }

    public function testTheJsonABrowserWritesIsRead(): void
    {
        $json = json_encode([
            'endpoint' => self::ENDPOINT,
            'expirationTime' => null,
            'keys' => ['p256dh' => self::P256DH, 'auth' => self::AUTH],
        ], JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
        $read = Subscription::fromJson($json);
        self::assertSame(self::ENDPOINT, $read->endpoint->expose());
        self::assertSame('auth', $read->keys->auth->name());
        $longest = $json . str_repeat(' ', Subscription::MOST_BYTES - \strlen($json));
        self::assertSame(self::ENDPOINT, Subscription::fromJson($longest)->endpoint->expose());
        self::assertSame(Kind::Subscription, self::refused($longest . ' ')->reason);
    }

    public function testJsonThatIsNoSubscriptionIsRefused(): void
    {
        $keys = '"keys":{"p256dh":"' . self::P256DH . '","auth":"' . self::AUTH . '"}';
        foreach ([
            'not json',
            '[]',
            '"text"',
            '{}',
            '{' . $keys . '}',
            '{"endpoint":7,' . $keys . '}',
            '{"endpoint":"' . self::ENDPOINT . '"}',
            '{"endpoint":"' . self::ENDPOINT . '","keys":"text"}',
            '{"endpoint":"' . self::ENDPOINT . '","keys":{"auth":"' . self::AUTH . '"}}',
            '{"endpoint":"' . self::ENDPOINT . '","keys":{"p256dh":"' . self::P256DH . '"}}',
            '{"endpoint":"' . self::ENDPOINT . '","keys":{"p256dh":"' . self::P256DH . '","auth":12}}',
            '{"endpoint":"' . self::ENDPOINT . '","more":' . str_repeat('[', 127) . str_repeat(']', 127) . ','
                . $keys . '}',
        ] as $json) {
            self::assertSame(Kind::Subscription, self::refused($json)->reason, $json);
        }
        $nested = '{"endpoint":"' . self::ENDPOINT . '","more":' . str_repeat('[', 126) . str_repeat(']', 126)
            . ',' . $keys . '}';
        self::assertSame(self::ENDPOINT, Subscription::fromJson($nested)->endpoint->expose());
    }

    public function testItShowsNeitherTheEndpointsPathNorTheSecret(): void
    {
        $subscription = Subscription::fromBase64Url(self::ENDPOINT, self::P256DH, Secret::named('auth', self::AUTH));
        $shown = print_r($subscription, true);
        self::assertStringContainsString('https://push.example.net', $shown);
        foreach ([$shown, var_export($subscription, true), print_r((array) $subscription, true)] as $any) {
            self::assertStringNotContainsString('JzLQ3raZ', $any);
            self::assertStringNotContainsString(self::AUTH, $any);
        }
    }
}
