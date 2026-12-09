<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use DateTimeImmutable;
use Lunarlight\Bytes\Extension;
use Lunarlight\Secret\Secret;
use Lunarlight\Webhook\Encoding;
use Lunarlight\Webhook\Hash;
use Lunarlight\Webhook\Key;
use Lunarlight\Webhook\Proof;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Sent;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verified;
use Lunarlight\Webhook\Verifier;
use PHPUnit\Framework\TestCase;

/**
 * A delivery is answered the same whichever engine checks it: the extension is only faster,
 * and what it has no word for is checked by the package.
 */
final class HandOffTest extends TestCase
{
    private const string SECRET = 'the-signing-key';

    private const string BODY = '{"event":"paid"}';

    private const int NOW = 1_800_000_000;

    public function testEitherEngineProvesTheSameOfADelivery(): void
    {
        $stamp = self::NOW . '.' . self::BODY;
        $url = 'https://example.com/hook';
        $deliveries = [
            'body:' . hash('sha256', self::BODY) => [
                Scheme::body('body'),
                ['body' => hash_hmac('sha256', self::BODY, self::SECRET)],
                null,
            ],
            'sha1:' . hash('sha256', self::BODY) => [
                Scheme::body('sha1', 'sha1=', Hash::Sha1, Encoding::Base64),
                ['sha1' => 'sha1=' . base64_encode(hash_hmac('sha1', self::BODY, self::SECRET, true))],
                null,
            ],
            'stamped:' . hash('sha256', $stamp) => [
                Scheme::stamped('stamped'),
                ['stamped' => 't=' . self::NOW . ',v1=' . hash_hmac('sha256', $stamp, self::SECRET)],
                null,
            ],
            'labelled:' . hash('sha256', $stamp) => [
                Scheme::stamped('labelled', 'sha256'),
                ['labelled' => 't=' . self::NOW . ',sha256=' . hash_hmac('sha256', $stamp, self::SECRET)],
                null,
            ],
            '' => [Scheme::token('token'), ['token' => self::SECRET], null],
            'twilio:' . hash('sha256', $url) => [
                Vendor::Twilio,
                ['X-Twilio-Signature' => base64_encode(hash_hmac('sha1', $url, self::SECRET, true))],
                new Sent('POST', $url),
            ],
            // A scheme of the package's own parts, which the extension has no word for.
            'another:' . hash('sha256', self::BODY) => [
                new Scheme('another', 'body'),
                ['body' => hash_hmac('sha256', self::BODY, self::SECRET)],
                null,
            ],
        ];
        foreach ($deliveries as $id => [$scheme, $headers, $sent]) {
            $body = $sent === null ? self::BODY : '';
            $now = new DateTimeImmutable('@' . self::NOW);
            $new = static fn(): Verifier => new Verifier($scheme, Secret::of(self::SECRET));
            $other = static fn(): Verifier => new Verifier($scheme, Secret::of('another key'));
            foreach ([
                [$new(), $other()],
                Extension::without(static fn(): array => [$new(), $other()]),
            ] as [$verifier, $wrong]) {
                $verified = $verifier->verify($headers, $body, $sent, $now);
                self::assertSame($id === '' ? null : $id, $verified->id);
                self::assertSame($id === '' ? Proof::Presented : Proof::Signed, $verified->proof);
                VerifierTest::assertRefused(
                    Reason::WrongSignature,
                    static fn(): Verified => $wrong->verify($headers, $body, $sent, $now),
                );
            }
        }
    }

    public function testEitherEngineSaysUntilWhenASignedTimeHolds(): void
    {
        $stamp = self::NOW . '.' . self::BODY;
        $headers = ['stamped' => 't=' . self::NOW . ',v1=' . hash_hmac('sha256', $stamp, self::SECRET)];
        $new = static fn(): Verifier => new Verifier(Scheme::stamped('stamped'), Secret::of(self::SECRET));
        $until = [];
        foreach ([$new(), Extension::without($new)] as $verifier) {
            $verified = $verifier->verify($headers, self::BODY, now: new DateTimeImmutable('@' . self::NOW));
            self::assertNotNull($verified->until);
            $until[] = $verified->until->format('U.u e');
        }
        self::assertSame($until[0], $until[1]);
        self::assertGreaterThan(self::NOW, (int) $until[0]);
    }

    public function testEitherEngineAcceptsADeliveryOnce(): void
    {
        $headers = ['body' => hash_hmac('sha256', self::BODY, self::SECRET)];
        $new = static fn(): Verifier => new Verifier(Scheme::body('body'), Secret::of(self::SECRET));
        $until = new DateTimeImmutable('@' . self::NOW + 60);
        foreach ([$new(), Extension::without($new)] as $verifier) {
            $verified = $verifier->verify($headers, self::BODY);
            $seen = new FakeSeen();
            self::assertSame($verified, $verified->once($seen, $until));
            self::assertEquals(['body:' . hash('sha256', self::BODY) => $until], $seen->until);
            VerifierTest::assertRefused(Reason::Replayed, static fn(): Verified => $verified->once($seen, $until));

            $seen->fails = true;
            $seen->says = 'no route to redis://:hunter2@cache.internal';
            $refused = VerifierTest::assertRefused(
                Reason::Unkept,
                static fn(): Verified => $verified->once($seen, $until),
                'RuntimeException: no route to redis://[REDACTED]@cache.internal',
            );
            self::assertSame(
                'RuntimeException: no route to redis://[REDACTED]@cache.internal',
                $refused->getPrevious()?->getMessage(),
            );
            self::assertNull($refused->getPrevious()->getPrevious());

            $token = new Verifier(
                Scheme::token('token'),
                Secret::of(self::SECRET),
            )->verify(['token' => self::SECRET], '');
            VerifierTest::assertRefused(
                Reason::Unidentified,
                static fn(): Verified => $token->once(new FakeSeen(), $until),
            );
        }
    }

    /** The engine's keys and addresses are text. Bytes that are none are still what a vendor signed with. */
    public function testWhatIsNotTextIsCheckedAllTheSame(): void
    {
        $key = "\xFF\xFE the key";
        $verified = new Verifier(Scheme::body('body'), Secret::of($key))
            ->verify(['body' => hash_hmac('sha256', self::BODY, $key)], self::BODY);
        self::assertSame('body:' . hash('sha256', self::BODY), $verified->id);

        $known = new Verifier(Scheme::body('body'), new Key(Secret::of(self::SECRET), "\xFF"))
            ->verify(['body' => hash_hmac('sha256', self::BODY, self::SECRET)], self::BODY);
        self::assertSame(Proof::Signed, $known->proof);

        $header = "x-\xFF";
        $named = new Verifier(Scheme::body($header), Secret::of(self::SECRET))
            ->verify([$header => hash_hmac('sha256', self::BODY, self::SECRET)], self::BODY);
        self::assertSame("{$header}:" . hash('sha256', self::BODY), $named->id);

        $url = "https://example.com/hook?a=\xFF";
        $sent = new Verifier(Vendor::Twilio, Secret::of(self::SECRET))->verify(
            ['X-Twilio-Signature' => base64_encode(hash_hmac('sha1', $url, self::SECRET, true))],
            '',
            new Sent('POST', $url),
        );
        self::assertSame(Proof::Signed, $sent->proof);
    }

    public function testNoKeyIsRefusedByEitherEngine(): void
    {
        $new = static fn(): Verifier => new Verifier(Vendor::Stripe);
        foreach ([$new(), Extension::without($new)] as $verifier) {
            VerifierTest::assertRefused(Reason::NoKey, static fn(): Verified => $verifier->verify([], ''));
        }
    }
}
