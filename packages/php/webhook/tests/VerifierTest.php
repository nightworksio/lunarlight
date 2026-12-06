<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use DateTimeImmutable;
use LogicException;
use Lunarlight\Webhook\Encoding;
use Lunarlight\Webhook\Hash;
use Lunarlight\Webhook\Key;
use Lunarlight\Webhook\Proof;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Sent;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verified;
use Lunarlight\Webhook\Verifier;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Throwable;

final class VerifierTest extends TestCase
{
    private const string SECRET = 'the-signing-key';

    public function testHeadersAreReadAsEveryFrameworkGivesThem(): void
    {
        $verifier = new Verifier(Scheme::body('X-Acme'), self::SECRET);
        $signature = hash_hmac('sha256', 'body', self::SECRET);
        foreach ([$signature, [$signature]] as $value) {
            $verified = $verifier->verify([7 => 'seven', 'other' => [null], 'x-aCME' => $value], 'body');
            self::assertSame(Proof::Signed, $verified->proof);
            self::assertSame('X-Acme:' . hash('sha256', 'body'), $verified->id);
        }
        self::assertRefused(
            Reason::Repeated,
            static fn(): Verified => $verifier->verify(['X-Acme' => $signature, 'x-acme' => $signature], 'body'),
            'X-Acme',
        );
        self::assertRefused(Reason::Missing, static fn(): Verified => $verifier->verify([], 'body'), 'X-Acme');
        self::assertRefused(
            Reason::Malformed,
            static fn(): Verified => $verifier->verify(['X-Acme' => [null]], 'body'),
            'X-Acme',
        );
    }

    public function testASchemeThatIsDescribedIsHexOfSha256UnlessItSaysOtherwise(): void
    {
        $verifier = new Verifier(Scheme::body('X-Acme', 'v=', Hash::Sha1, Encoding::Base64), 'old', self::SECRET);
        $signature = base64_encode(hash_hmac('sha1', 'body', self::SECRET, true));
        self::assertSame(Proof::Signed, $verifier->verify(['X-Acme' => "v={$signature}"], 'body')->proof);
    }

    public function testTheTimeIsThisMomentUnlessItIsGiven(): void
    {
        $verifier = new Verifier(Scheme::stamped('X-Acme'), self::SECRET);
        self::assertSame(Proof::Signed, $verifier->verify(self::stamped((string) time()), 'body')->proof);
        self::assertRefused(
            Reason::OutsideTolerance,
            static fn(): Verified => $verifier->verify(self::stamped((string) (time() - 400)), 'body'),
        );
    }

    /** @return iterable<string, array{string, string, bool}> */
    public static function times(): iterable
    {
        yield 'as late as it may be' => ['1000', '1970-01-01T00:21:40Z', true];
        yield 'a microsecond later' => ['1000', '1970-01-01T00:21:40.000001Z', false];
        yield 'as early as it may be' => ['1000', '1970-01-01T00:11:40Z', true];
        yield 'a microsecond earlier' => ['1000', '1970-01-01T00:11:39.999999Z', false];
        yield 'with zeros before it' => ['00000000000000000001000', '1970-01-01T00:16:40Z', true];
        yield 'the last there is' => ['253402207200', '9999-12-30T22:00:00Z', true];
    }

    #[DataProvider('times')]
    public function testASignedTimeIsAcceptedForFiveMinutes(string $time, string $now, bool $accepted): void
    {
        $verifier = new Verifier(Scheme::stamped('X-Acme'), self::SECRET);
        $verify = static fn(): Verified => $verifier
            ->verify(self::stamped($time), 'body', now: new DateTimeImmutable($now));
        if ($accepted) {
            self::assertSame(Proof::Signed, $verify()->proof);
        } else {
            self::assertRefused(Reason::OutsideTolerance, $verify);
        }
    }

    public function testWhatIsNoTimeIsMalformed(): void
    {
        $verifier = new Verifier(Scheme::stamped('X-Acme'), self::SECRET);
        foreach (['', '-1', '1 2', '1e3', '253402207201', '9999999999999999999'] as $time) {
            self::assertRefused(
                Reason::Malformed,
                static fn(): Verified => $verifier
                    ->verify(self::stamped($time), 'body', now: new DateTimeImmutable('@1')),
                'X-Acme',
            );
        }
        $slack = new Verifier(Vendor::Slack, self::SECRET);
        foreach (['noon', "1\n"] as $time) {
            self::assertRefused(
                Reason::Malformed,
                static fn(): Verified => $slack->verify(
                    ['X-Slack-Signature' => 'v0=00', 'X-Slack-Request-Timestamp' => $time],
                    'body',
                ),
                'x-slack-request-timestamp',
            );
        }
    }

    public function testSixteenSignaturesAreTried(): void
    {
        $verifier = new Verifier(Scheme::stamped('X-Acme'), self::SECRET);
        $now = new DateTimeImmutable('@1000');
        $signature = hash_hmac('sha256', '1000.body', self::SECRET);
        $after = static fn(int $others): array
            => ['X-Acme' => 't=1000' . str_repeat(',v1=00', $others) . ",v1={$signature}"];

        self::assertSame(Proof::Signed, $verifier->verify($after(15), 'body', now: $now)->proof);
        self::assertRefused(
            Reason::WrongSignature,
            static fn(): Verified => $verifier->verify($after(16), 'body', now: $now),
        );
    }

    /** A byte that is no UTF-8 reads as `form_urlencoded` reads it. */
    public function testAFormIsReadAsEveryLanguageReadsIt(): void
    {
        $x = "\u{FFFD}";
        $fields = [
            '%61%F1%80%80%E1%80%C2%62%80%63%80%BF%64' => "a{$x}{$x}{$x}b{$x}c{$x}{$x}d",
            '%F0%80+%ED%A0%80+%F4%90+%C0%AF+%FF' => "{$x}{$x} {$x}{$x}{$x} {$x}{$x} {$x}{$x} {$x}",
            '%E0%A0+%ED%80+%F0%90%80+%F0%90+%F4%80%80+%F4%80+%F1%80' => "{$x} {$x} {$x} {$x} {$x} {$x} {$x}",
            '%C3%A9%E0%A0%80%ED%9F%BF%EE%80%80%F0%90%80%80%F1%80%80%80%F4%8F%BF%BF'
                => "\u{E9}\u{800}\u{D7FF}\u{E000}\u{10000}\u{40000}\u{10FFFF}",
        ];
        foreach ($fields as $sent => $meant) {
            $url = 'https://example.com/hook';
            $signature = base64_encode(hash_hmac('sha1', "{$url}10210{$meant}91099", self::SECRET, true));
            $verified = new Verifier(Vendor::Twilio, self::SECRET)->verify(
                ['X-Twilio-Signature' => $signature],
                "9=9&9=10&10=2&&10={$sent}&10=2",
                new Sent('POST', $url),
            );
            self::assertSame(Proof::Signed, $verified->proof);
        }
    }

    public function testTheHashOfABodyMayBeInCapitals(): void
    {
        $url = 'https://example.com/hook?bodySHA256=' . strtoupper(hash('sha256', 'body'));
        $signature = base64_encode(hash_hmac('sha1', $url, self::SECRET, true));
        $verified = new Verifier(Vendor::Twilio, self::SECRET)
            ->verify(['X-Twilio-Signature' => $signature], 'body', new Sent('POST', $url));
        self::assertSame(Proof::Signed, $verified->proof);
    }

    public function testTheFirstOfEachSettingCounts(): void
    {
        $sent = new Sent('POST', 'https://example.com/hook');
        $verified = new Verifier(Vendor::Twilio, new Key(self::SECRET, 'a=b'))->verify([
            'X-Twilio-Signature' => base64_encode(hash_hmac('sha256', $sent->expose(), self::SECRET, true)),
            'X-Twilio-Webhooks-Signature-Settings'
                => 'algorithm, algorithm=HMAC_SHA256 , key=a=b,algorithm=HMAC_SHA1,key=c',
        ], '', $sent);
        self::assertSame(Proof::Signed, $verified->proof);
    }

    public function testNothingShowsASecret(): void
    {
        ini_set('zend.exception_ignore_args', '0');
        $sent = new Sent('POST', 'https://example.com/the-url-token');
        $key = new Key(self::SECRET);
        $verifier = new Verifier(Vendor::Stripe, $key, self::SECRET);
        $signature = hash_hmac('sha256', '1000.the-body', self::SECRET);
        $shown = print_r([$sent, $key, $verifier], true) . var_export([$sent, $key], true) . json_encode([$sent, $key]);
        $refused = [];
        foreach (["t=1000,v1={$signature}", 't=1000,v1=00', 'the-header', ''] as $header) {
            try {
                $verifier->verify(['Stripe-Signature' => $header], 'the-body', $sent);
                self::fail('it is refused');
            } catch (Refused $thrown) {
                $refused[] = $thrown->reason;
                $shown .= print_r($thrown, true) . $thrown;
            }
        }
        self::assertSame(
            [Reason::OutsideTolerance, Reason::WrongSignature, Reason::Malformed, Reason::Malformed],
            $refused,
        );
        foreach ([self::SECRET, 'the-url-token', 'the-body', 'the-header', $signature] as $secret) {
            self::assertStringNotContainsString($secret, $shown);
        }
        foreach ([$sent, $key, $verifier] as $holder) {
            try {
                serialize($holder);
                self::fail('it is not written anywhere');
            } catch (Throwable $thrown) {
                self::assertStringContainsString('SensitiveParameterValue', $thrown->getMessage());
            }
        }
        self::assertSame(self::SECRET, $key->expose());
    }

    public function testForgejoAndGiteaAreRefusedByTheHeaderThatWasRead(): void
    {
        $verifier = new Verifier(Vendor::ForgejoGitea, self::SECRET);
        self::assertRefused(
            Reason::Missing,
            static fn(): Verified => $verifier->verify(['X-Hub-Signature-256' => 'sha256=00'], 'body'),
            'x-forgejo-signature or x-gitea-signature',
        );
        self::assertRefused(
            Reason::Malformed,
            static fn(): Verified => $verifier->verify(['X-Gitea-Signature' => 'z'], 'body'),
            'x-gitea-signature',
        );
        self::assertRefused(
            Reason::Malformed,
            static fn(): Verified => $verifier->verify(['X-Forgejo-Signature' => 'z', 'X-Gitea-Signature' => '00'], 'body'),
            'x-forgejo-signature',
        );
        $signature = hash_hmac('sha256', 'body', self::SECRET);
        foreach (['X-Forgejo-Signature', 'X-Gitea-Signature'] as $header) {
            $verified = $verifier->verify([$header => $signature], 'body');
            self::assertSame('forgejo_gitea:' . hash('sha256', 'body'), $verified->id);
        }
    }

    public function testADeliveryIsAcceptedOnce(): void
    {
        $verified = new Verifier(Scheme::stamped('X-Acme'), self::SECRET)
            ->verify(self::stamped('1000'), 'body', now: new DateTimeImmutable('@900'));
        $id = (string) $verified->id;
        self::assertEquals(new DateTimeImmutable('@1300'), $verified->until, 'its signed time and five minutes');
        $untimed = new Verifier(Scheme::body('X-Acme'), self::SECRET)
            ->verify(['X-Acme' => hash_hmac('sha256', 'body', self::SECRET)], 'body');
        self::assertNull($untimed->until);
        $seen = new FakeSeen();
        self::assertSame($verified, $verified->once($seen, new DateTimeImmutable('@1299')));
        self::assertEquals(new DateTimeImmutable('@1300'), $seen->until[$id], 'for as long as its time is accepted');
        self::assertRefused(
            Reason::Replayed,
            static fn(): Verified => $verified->once($seen, new DateTimeImmutable('@1')),
        );

        $seen = new FakeSeen();
        $verified->once($seen, new DateTimeImmutable('@1301'));
        self::assertEquals(new DateTimeImmutable('@1301'), $seen->until[$id]);

        $seen->fails = true;
        $refused = self::assertRefused(
            Reason::Unkept,
            static fn(): Verified => $verified->once($seen, new DateTimeImmutable('@1')),
        );
        self::assertSame('the store is away', $refused->getPrevious()?->getMessage());

        $shown = new Verified(Proof::Presented);
        self::assertRefused(
            Reason::Unidentified,
            static fn(): Verified => $shown->once(new FakeSeen(), new DateTimeImmutable()),
        );
    }

    /** @return array<string, string> */
    private static function stamped(string $time): array
    {
        return ['X-Acme' => "t={$time},v1=" . hash_hmac('sha256', "{$time}.body", self::SECRET)];
    }

    /** @param callable(): mixed $verify */
    public static function assertRefused(Reason $reason, callable $verify, ?string $what = null): Refused
    {
        try {
            $verify();
        } catch (Refused $refused) {
            self::assertSame($reason, $refused->reason);
            self::assertSame($what, $refused->what);
            self::assertSame($reason->message($what ?? ''), $refused->getMessage());

            return $refused;
        }
        throw new LogicException('it was accepted');
    }
}
