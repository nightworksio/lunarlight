<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use Closure;
use DateTimeImmutable;
use LogicException;
use Lunarlight\Secret\Secret;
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
use RuntimeException;
use Throwable;

final class VerifierTest extends TestCase
{
    private const string SECRET = 'the-signing-key';

    public function testHeadersAreReadAsEveryFrameworkGivesThem(): void
    {
        $verifier = new Verifier(Scheme::body('X-Acme'), self::secret());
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
        $verifier = new Verifier(
            Scheme::body('X-Acme', 'v=', Hash::Sha1, Encoding::Base64),
            Secret::of('old'),
            self::secret(),
        );
        $signature = base64_encode(hash_hmac('sha1', 'body', self::SECRET, true));
        self::assertSame(Proof::Signed, $verifier->verify(['X-Acme' => "v={$signature}"], 'body')->proof);
    }

    public function testTheTimeIsThisMomentUnlessItIsGiven(): void
    {
        $verifier = new Verifier(Scheme::stamped('X-Acme'), self::secret());
        self::assertSame(Proof::Signed, $verifier->verify(self::stamped((string) time()), 'body')->proof);
        self::assertRefused(
            Reason::OutsideTolerance,
            static fn(): Verified => $verifier->verify(self::stamped((string) (time() - 400)), 'body'),
        );
    }

    public function testAStampedSchemeNamesItsSignaturesByTheLabelItIsGiven(): void
    {
        $time = (string) time();
        $signature = hash_hmac('sha256', "{$time}.body", self::SECRET);
        $labelled = new Verifier(Scheme::stamped('X-Acme', 'sha256'), self::secret());
        self::assertSame(
            Proof::Signed,
            $labelled->verify(['X-Acme' => "t={$time},sha256={$signature}"], 'body')->proof,
        );
        self::assertRefused(
            Reason::Malformed,
            static fn(): Verified => $labelled->verify(self::stamped($time), 'body'),
            'X-Acme',
        );
        foreach (['', 't', 'v1,v2', 'v1=v2'] as $label) {
            $verifier = new Verifier(Scheme::stamped('X-Acme', $label), self::secret());
            self::assertRefused(
                Reason::Malformed,
                static fn(): Verified => $verifier->verify(['X-Acme' => "t={$time},{$label}={$signature}"], 'body'),
                'X-Acme',
            );
        }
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
        $verifier = new Verifier(Scheme::stamped('X-Acme'), self::secret());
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
        $verifier = new Verifier(Scheme::stamped('X-Acme'), self::secret());
        foreach (['', '-1', '1 2', '1e3', '253402207201', '9999999999999999999'] as $time) {
            self::assertRefused(
                Reason::Malformed,
                static fn(): Verified => $verifier
                    ->verify(self::stamped($time), 'body', now: new DateTimeImmutable('@1')),
                'X-Acme',
            );
        }
        $slack = new Verifier(Vendor::Slack, self::secret());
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
        $verifier = new Verifier(Scheme::stamped('X-Acme'), self::secret());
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
            $verified = new Verifier(Vendor::Twilio, self::secret())->verify(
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
        $verified = new Verifier(Vendor::Twilio, self::secret())
            ->verify(['X-Twilio-Signature' => $signature], 'body', new Sent('POST', $url));
        self::assertSame(Proof::Signed, $verified->proof);
    }

    public function testTheFirstOfEachSettingCounts(): void
    {
        $sent = new Sent('POST', 'https://example.com/hook');
        $verified = new Verifier(Vendor::Twilio, new Key(self::secret(), 'a=b'))->verify([
            'X-Twilio-Signature' => base64_encode(hash_hmac('sha256', $sent->expose(), self::SECRET, true)),
            'X-Twilio-Webhooks-Signature-Settings'
                => 'algorithm, algorithm=HMAC_SHA256 , key=a=b,algorithm=HMAC_SHA1,key=c',
        ], '', $sent);
        self::assertSame(Proof::Signed, $verified->proof);
    }

    /**
     * Every way PHP has of writing a value out, held to what a key, an address and a verifier
     * show: nothing of what they hold.
     *
     * @return array<string, array{Closure(mixed): string}>
     */
    public static function printers(): array
    {
        $captured = static fn(callable $print): Closure => static function (mixed $value) use ($print): string {
            ob_start();
            try {
                $print($value);
            } finally {
                $printed = (string) ob_get_clean();
            }

            return $printed;
        };

        return [
            'var_dump' => [$captured(var_dump(...))],
            'print_r' => [static fn(mixed $value): string => print_r($value, true)],
            'var_export' => [static fn(mixed $value): string => var_export($value, true)],
            'debug_zval_dump' => [$captured(debug_zval_dump(...))],
            '(array)' => [static fn(mixed $value): string => print_r(array_map(
                static fn(mixed $one): array => (array) $one,
                (array) $value,
            ), true)],
            'json_encode' => [
                static fn(mixed $value): string => (string) json_encode($value, JSON_PARTIAL_OUTPUT_ON_ERROR),
            ],
            'serialize' => [static function (mixed $value): string {
                try {
                    return serialize($value);
                } catch (Throwable $refused) {
                    return $refused::class . ': ' . $refused->getMessage();
                }
            }],
        ];
    }

    /** @param Closure(mixed): string $printed */
    #[DataProvider('printers')]
    public function testNoPrinterShowsAKeyOrAnAddress(Closure $printed): void
    {
        $sent = new Sent('POST', 'https://example.com/the-url-token');
        $named = new Key(Secret::named('STRIPE', self::SECRET), 'the-key-id');
        $verifier = new Verifier(Vendor::Stripe, $named, self::secret());
        foreach ([$sent, $named, new Key(self::secret()), $verifier, [$sent, $named, $verifier]] as $holder) {
            $shown = $printed($holder);
            self::assertNotSame('', $shown);
            foreach ([self::SECRET, 'the-url-token'] as $secret) {
                self::assertStringNotContainsString($secret, $shown);
            }
        }
    }

    public function testAKeyIsNotWrittenAnywhere(): void
    {
        $key = new Key(self::secret(), 'id');
        foreach ([
            new Sent('POST', 'https://example.com/the-url-token'),
            $key,
            new Verifier(Vendor::Stripe, $key),
        ] as $holder) {
            try {
                serialize($holder);
                self::fail('it is not written anywhere');
            } catch (Throwable $thrown) {
                self::assertStringNotContainsString(self::SECRET, $thrown->getMessage());
            }
        }
        self::assertSame(self::SECRET, $key->expose());
        self::assertSame(self::SECRET, $key->secret->expose());
        self::assertSame('id', $key->id);
        self::assertNull(new Key(self::secret())->id);
    }

    public function testAKeyShowsItsRedactionAndItsIdAndIsNotMadeFromASerialisedText(): void
    {
        self::assertSame(
            ['secret' => '[REDACTED:STRIPE]', 'id' => 'the-key-id'],
            new Key(Secret::named('STRIPE', self::SECRET), 'the-key-id')->__debugInfo(),
        );
        self::assertSame(['secret' => '[REDACTED]', 'id' => null], new Key(self::secret())->__debugInfo());
        try {
            serialize(new Key(self::secret()));
            self::fail('a key was serialised');
        } catch (LogicException $error) {
            self::assertSame('a key is not serialised: expose it where it has to be used', $error->getMessage());
        }
        $this->expectException(LogicException::class);
        $this->expectExceptionMessage('a key is not unserialised: make it with new Key');
        unserialize('O:' . \strlen(Key::class) . ':"' . Key::class . '":0:{}');
    }

    /** With the arguments of a trace kept, which a server's settings may do. */
    public function testNoRefusalShowsWhatWasPresented(): void
    {
        $ignored = ini_set('zend.exception_ignore_args', '0');
        try {
            $sent = new Sent('POST', 'https://example.com/the-url-token');
            $verifier = new Verifier(Vendor::Stripe, new Key(self::secret()), self::secret());
            $signature = hash_hmac('sha256', '1000.the-body', self::SECRET);
            $shown = '';
            $refused = [];
            foreach (["t=1000,v1={$signature}", 't=1000,v1=00', 'the-header', ''] as $header) {
                try {
                    $verifier->verify(['Stripe-Signature' => $header], 'the-body', $sent);
                    self::fail('it is refused');
                } catch (Refused $thrown) {
                    $refused[] = $thrown->reason;
                    $shown .= $thrown . $thrown->getTraceAsString() . print_r(self::arguments($thrown), true)
                        . var_export(self::arguments($thrown), true);
                }
            }
        } finally {
            ini_set('zend.exception_ignore_args', (string) $ignored);
        }
        self::assertSame(
            [Reason::OutsideTolerance, Reason::WrongSignature, Reason::Malformed, Reason::Malformed],
            $refused,
        );
        self::assertStringContainsString('SensitiveParameterValue', $shown, 'the arguments were kept, and are hidden');
        foreach ([self::SECRET, 'the-url-token', 'the-body', 'the-header', $signature] as $secret) {
            self::assertStringNotContainsString($secret, $shown);
        }
    }

    /**
     * A store's own error quotes what it connects with, and an exception prints the ones before it.
     * The arguments of a trace are kept, which a server's settings may do, and PHP's production
     * settings do not, so that the store is seen hidden among them.
     */
    public function testARefusalShowsNoCredentialTheStoreQuoted(): void
    {
        $verified = new Verifier(Scheme::body('X-Acme'), self::secret())
            ->verify(['X-Acme' => hash_hmac('sha256', 'body', self::SECRET)], 'body');
        $seen = new FakeSeen();
        $seen->fails = true;
        $seen->says = 'could not connect to postgres://app:hunter2@db.internal/webhooks: password=hunter2 refused';
        $ignored = ini_set('zend.exception_ignore_args', '0');
        try {
            $refused = self::assertRefused(
                Reason::Unkept,
                static fn(): Verified => $verified->once($seen, new DateTimeImmutable('@1')),
                'RuntimeException: could not connect to postgres://[REDACTED]@db.internal/webhooks: '
                    . 'password=[REDACTED] refused',
            );
        } finally {
            ini_set('zend.exception_ignore_args', (string) $ignored);
        }
        $before = $refused->getPrevious();
        self::assertInstanceOf(RuntimeException::class, $before);
        self::assertSame(
            'RuntimeException: could not connect to postgres://[REDACTED]@db.internal/webhooks: password=[REDACTED] '
                . 'refused',
            $before->getMessage(),
            'what the store said, without the credentials in it',
        );
        self::assertNull($before->getPrevious(), 'and nothing of what came before it');
        $shown = [
            (string) $refused,
            (string) $before,
            print_r(self::arguments($refused), true),
            print_r(self::arguments($before), true),
        ];
        self::assertStringContainsString(
            'SensitiveParameterValue',
            $shown[2],
            'the store is hidden with what it holds',
        );
        foreach ($shown as $shown) {
            self::assertIsString($shown);
            self::assertStringNotContainsString('hunter2', $shown);
        }
    }

    public function testForgejoAndGiteaAreRefusedByTheHeaderThatWasRead(): void
    {
        $verifier = new Verifier(Vendor::ForgejoGitea, self::secret());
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
            static fn(): Verified => $verifier->verify(
                ['X-Forgejo-Signature' => 'z', 'X-Gitea-Signature' => '00'],
                'body',
            ),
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
        $verified = new Verifier(Scheme::stamped('X-Acme'), self::secret())
            ->verify(self::stamped('1000'), 'body', now: new DateTimeImmutable('@900'));
        $id = (string) $verified->id;
        self::assertEquals(new DateTimeImmutable('@1300'), $verified->until, 'its signed time and five minutes');
        $untimed = new Verifier(Scheme::body('X-Acme'), self::secret())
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
            'RuntimeException: the store is away',
        );
        self::assertSame('RuntimeException: the store is away', $refused->getPrevious()?->getMessage());

        $shown = new Verified(Proof::Presented);
        self::assertRefused(
            Reason::Unidentified,
            static fn(): Verified => $shown->once(new FakeSeen(), new DateTimeImmutable()),
        );
    }

    public function testEachSchemeProvesTheDeliveryItSigns(): void
    {
        $body = '{"event":"paid"}';
        $now = 1_800_000_000;
        $stamp = "{$now}.{$body}";
        $url = 'https://example.com/hook';
        $deliveries = [
            'body:' . hash('sha256', $body) => [
                Scheme::body('body'),
                ['body' => hash_hmac('sha256', $body, self::SECRET)],
                null,
            ],
            'sha1:' . hash('sha256', $body) => [
                Scheme::body('sha1', 'sha1=', Hash::Sha1, Encoding::Base64),
                ['sha1' => 'sha1=' . base64_encode(hash_hmac('sha1', $body, self::SECRET, true))],
                null,
            ],
            'stamped:' . hash('sha256', $stamp) => [
                Scheme::stamped('stamped'),
                ['stamped' => "t={$now},v1=" . hash_hmac('sha256', $stamp, self::SECRET)],
                null,
            ],
            'labelled:' . hash('sha256', $stamp) => [
                Scheme::stamped('labelled', 'sha256'),
                ['labelled' => "t={$now},sha256=" . hash_hmac('sha256', $stamp, self::SECRET)],
                null,
            ],
            '' => [Scheme::token('token'), ['token' => self::SECRET], null],
            'twilio:' . hash('sha256', $url) => [
                Vendor::Twilio,
                ['X-Twilio-Signature' => base64_encode(hash_hmac('sha1', $url, self::SECRET, true))],
                new Sent('POST', $url),
            ],
            // A scheme made of its parts, which no constructor of a scheme names.
            'another:' . hash('sha256', $body) => [
                new Scheme('another', 'body'),
                ['body' => hash_hmac('sha256', $body, self::SECRET)],
                null,
            ],
        ];
        foreach ($deliveries as $id => [$scheme, $headers, $sent]) {
            $sentBody = $sent === null ? $body : '';
            $at = new DateTimeImmutable("@{$now}");
            $verified = new Verifier($scheme, self::secret())->verify($headers, $sentBody, $sent, $at);
            self::assertSame($id === '' ? null : $id, $verified->id);
            self::assertSame($id === '' ? Proof::Presented : Proof::Signed, $verified->proof);
            $wrong = new Verifier($scheme, Secret::of('another key'));
            self::assertRefused(
                Reason::WrongSignature,
                static fn(): Verified => $wrong->verify($headers, $sentBody, $sent, $at),
            );
        }
    }

    /** Keys, names and addresses that are not UTF-8 are what a vendor signed with as much as text is. */
    public function testWhatIsNotTextIsCheckedAllTheSame(): void
    {
        $body = '{"event":"paid"}';
        $key = "\xFF\xFE the key";
        $verified = new Verifier(Scheme::body('body'), Secret::of($key))
            ->verify(['body' => hash_hmac('sha256', $body, $key)], $body);
        self::assertSame('body:' . hash('sha256', $body), $verified->id);

        $known = new Verifier(Scheme::body('body'), new Key(self::secret(), "\xFF"))
            ->verify(['body' => hash_hmac('sha256', $body, self::SECRET)], $body);
        self::assertSame(Proof::Signed, $known->proof);

        $header = "x-\xFF";
        $named = new Verifier(Scheme::body($header), self::secret())
            ->verify([$header => hash_hmac('sha256', $body, self::SECRET)], $body);
        self::assertSame("{$header}:" . hash('sha256', $body), $named->id);

        $url = "https://example.com/hook?a=\xFF";
        $sent = new Verifier(Vendor::Twilio, self::secret())->verify(
            ['X-Twilio-Signature' => base64_encode(hash_hmac('sha1', $url, self::SECRET, true))],
            '',
            new Sent('POST', $url),
        );
        self::assertSame(Proof::Signed, $sent->proof);
    }

    public function testNoKeyIsRefused(): void
    {
        $verifier = new Verifier(Vendor::Stripe);
        self::assertRefused(Reason::NoKey, static fn(): Verified => $verifier->verify([], ''));
    }

    /** @return array<string, string> */
    private static function stamped(string $time): array
    {
        return ['X-Acme' => "t={$time},v1=" . hash_hmac('sha256', "{$time}.body", self::SECRET)];
    }

    private static function secret(): Secret
    {
        return Secret::of(self::SECRET);
    }

    /**
     * What the package's own calls were made with, as a trace keeps it. The whole trace is
     * not printed: its other frames hold the test and all it reaches.
     *
     * @return list<mixed>
     */
    private static function arguments(Throwable $thrown): array
    {
        $arguments = [];
        foreach ($thrown->getTrace() as $frame) {
            $class = $frame['class'] ?? '';
            if (str_starts_with($class, 'Lunarlight\\Webhook\\') && !str_contains($class, '\\Tests\\')) {
                $arguments[] = $frame['args'] ?? [];
            }
        }

        return $arguments;
    }

    /** @param callable(): mixed $verify */
    public static function assertRefused(Reason $reason, callable $verify, ?string $what = null): Refused
    {
        try {
            $verify();
        } catch (Refused $refused) {
            self::assertSame($reason, $refused->reason);
            self::assertSame($what, $refused->what);
            // Which time is not accepted is said where that is told.
            self::assertSame($reason->message($what ?? '', $refused->timing), $refused->getMessage());

            return $refused;
        }
        throw new LogicException('it was accepted');
    }
}
