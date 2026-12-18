<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Webhook\IdTokenRules;
use Lunarlight\Webhook\Key;
use Lunarlight\Webhook\OpenId;
use Lunarlight\Webhook\Proof;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Sent;
use Lunarlight\Webhook\Signer;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verifier;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;

/**
 * What each of the extension's webhook classes answers, held to the value: a key and how a delivery
 * was sent, the headers a signer writes, what a verifier proves, and what a dump of each shows, each
 * with a value no default holds, so that a method that answered anything else would be told apart.
 */
final class WebhookAnswersTest extends TestCase
{
    private const string KEY = 'whsec_' . 'pinned-for-a-test';

    public function testASchemeIsBoundedByTheseMosts(): void
    {
        self::assertSame(
            [1200, 16],
            [
                new ReflectionClassConstant(Scheme::class, 'MOST_TOLERANCE')->getValue(),
                new ReflectionClassConstant(Scheme::class, 'MOST_SIGNATURES')->getValue(),
            ],
        );
    }

    public function testAKeyAndHowADeliveryWasSentAnswerWhatTheyWereGiven(): void
    {
        $key = new Key(self::KEY, 'key-7');
        $sent = new Sent('PUT', 'https://hooks.example.test/in?a=b');

        self::assertSame([self::KEY, 'key-7'], [$key->expose(), $key->id]);
        self::assertSame(['PUT', 'https://hooks.example.test/in?a=b'], [$sent->method, $sent->expose()]);
        self::assertSame(['id' => 'key-7', 'secret' => '[REDACTED]'], $key->__debugInfo());
        self::assertSame(['method' => 'PUT', 'url' => '[REDACTED]'], $sent->__debugInfo());
    }

    public function testIdTokenRulesShowTheRedactionOfWhatTheyHold(): void
    {
        $rules = new IdTokenRules(['https://issuer.example'], ['us'], null, null, ['EdDSA'], [], []);
        self::assertSame(['rules' => '[REDACTED]'], $rules->__debugInfo());
        $nonced = new IdTokenRules(['https://issuer.example'], ['us'], null, 'n-0451', ['EdDSA'], [], []);
        self::assertSame(['rules' => '[REDACTED]', 'nonce' => '[REDACTED]'], $nonced->__debugInfo());
    }

    public function testASignerWritesTheVendorsHeaders(): void
    {
        $at = new DateTimeImmutable('@1767225600');
        $headers = new Signer(Vendor::Stripe, self::KEY)->sign('{"id":"evt_9"}', $at);
        $mac = hash_hmac('sha256', '1767225600.{"id":"evt_9"}', self::KEY);

        self::assertSame(['stripe-signature' => "t=1767225600,v1={$mac}"], $headers);
        self::assertSame(
            ['scheme' => 'stripe', 'key' => '[REDACTED]'],
            new Signer(Vendor::Stripe, self::KEY)->__debugInfo(),
        );
    }

    public function testAVerifierProvesTheSchemeAndTheAddress(): void
    {
        $url = 'https://hooks.example.test/twilio';
        $signature = base64_encode(hash_hmac('sha1', $url, self::KEY, true));
        $verifier = new Verifier(Vendor::Twilio, new Key(self::KEY));

        $verified = $verifier->verify(['X-Twilio-Signature' => $signature], '', new Sent('POST', $url));

        self::assertSame(['twilio', Proof::Signed], [$verified->scheme, $verified->proof]);
        self::assertSame('twilio', Scheme::vendor(Vendor::Twilio)->name);
        self::assertSame(['scheme' => 'twilio', 'keys' => '[REDACTED]'], $verifier->__debugInfo());
    }

    public function testAnOpenIdShowsItsAudienceAlone(): void
    {
        self::assertSame(
            ['audience' => 'https://push.example.test', 'email' => '[REDACTED]'],
            OpenId::google('https://push.example.test', 'pusher@example.iam.gserviceaccount.com')->__debugInfo(),
        );
    }
}
