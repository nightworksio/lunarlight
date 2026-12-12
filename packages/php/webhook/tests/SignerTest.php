<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use Closure;
use DateTimeImmutable;
use LogicException;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Secret\Secret;
use Lunarlight\Webhook\Encoding;
use Lunarlight\Webhook\Hash;
use Lunarlight\Webhook\Key;
use Lunarlight\Webhook\PrivateKey;
use Lunarlight\Webhook\Proof;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Sent;
use Lunarlight\Webhook\Signer;
use Lunarlight\Webhook\Unsigned;
use Lunarlight\Webhook\UnsignedReason;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verifier;
use PHPUnit\Framework\TestCase;

final class SignerTest extends TestCase
{
    private const string SECRET = 'an invented signing secret';

    private static function at(): DateTimeImmutable
    {
        return new DateTimeImmutable('@1800000000');
    }

    /**
     * What `sign` answers with the signer `make` makes.
     *
     * @template T
     *
     * @param Closure(): Signer $make
     * @param Closure(Signer): T $sign
     *
     * @return T
     */
    private static function signed(Closure $make, Closure $sign): mixed
    {
        return $sign($make());
    }

    /** @param Closure(): Signer $make */
    private static function refused(UnsignedReason $reason, Closure $make, Closure $sign): void
    {
        try {
            $sign($make());
        } catch (Unsigned $unsigned) {
            self::assertSame($reason, $unsigned->reason);
            self::assertSame($reason->message(), $unsigned->getMessage());

            return;
        }
        throw new LogicException('it was signed');
    }

    private static function shared(Vendor|Scheme $scheme, Key|PrivateKey|Secret|null $key = null): Closure
    {
        return static fn(): Signer => new Signer($scheme, $key ?? Secret::of(self::SECRET));
    }

    public function testWhatIsSignedIsAccepted(): void
    {
        $scheme = Scheme::stamped('x-signature');
        $signer = new Signer($scheme, Secret::of(self::SECRET));
        $headers = $signer->sign('{}', self::at());
        self::assertSame(
            Proof::Signed,
            new Verifier($scheme, Secret::of(self::SECRET))->verify($headers, '{}', now: self::at())->proof,
        );
    }

    public function testAStampedDeliveryCarriesItsTimeAndIsAccepted(): void
    {
        $scheme = Scheme::stamped('x-signature');
        $headers = self::signed(
            self::shared($scheme),
            static fn(Signer $signer): array => $signer->sign('{}', self::at()),
        );
        self::assertSame(['x-signature'], array_keys($headers));
        self::assertMatchesRegularExpression('/^t=1800000000,v1=[0-9a-f]{64}$/D', $headers['x-signature']);
        $verified = new Verifier($scheme, Secret::of(self::SECRET))->verify($headers, '{}', now: self::at());
        self::assertSame(Proof::Signed, $verified->proof);
    }

    public function testAStampMayNameItsSignatureByAnotherLabel(): void
    {
        $scheme = Scheme::stamped('x-hub-signature', 'sha256');
        $own = self::signed(
            self::shared($scheme),
            static fn(Signer $signer): array => $signer->sign('{}', self::at()),
        );
        self::assertStringStartsWith('t=1800000000,sha256=', $own['x-hub-signature']);
        self::assertSame(
            Proof::Signed,
            new Verifier($scheme, Secret::of(self::SECRET))->verify($own, '{}', now: self::at())->proof,
        );
    }

    public function testALabelNoDeliveryCanCarryIsNotSignedUnder(): void
    {
        foreach (['', 't', 'v1,v2', 'v1=v2'] as $label) {
            self::refused(
                UnsignedReason::Label,
                self::shared(Scheme::stamped('x-signature', $label)),
                static fn(Signer $signer): array => $signer->sign('{}', self::at()),
            );
        }
    }

    public function testForgejoWritesGiteasHeaderBesideItsOwn(): void
    {
        $headers = self::signed(
            self::shared(Vendor::ForgejoGitea),
            static fn(Signer $signer): array => $signer->sign('{}', self::at()),
        );
        self::assertSame(['x-forgejo-signature', 'x-gitea-signature'], array_keys($headers));
        self::assertSame($headers['x-forgejo-signature'], $headers['x-gitea-signature']);
    }

    public function testASchemeThatSignsNothingIsNotSigned(): void
    {
        foreach ([Vendor::GitLabToken, Vendor::GoogleAds, Vendor::MatrixAppservice] as $vendor) {
            self::refused(
                UnsignedReason::Presented,
                self::shared($vendor),
                static fn(Signer $signer): array => $signer->sign('{}', self::at()),
            );
        }
    }

    public function testATextEncodingWritesNoSignature(): void
    {
        self::refused(
            UnsignedReason::Encoding,
            self::shared(Scheme::body('x-signature', '', Hash::Sha256, Encoding::Text)),
            static fn(Signer $signer): array => $signer->sign('', self::at()),
        );
    }

    public function testAKeyOfTheWrongKindIsRefused(): void
    {
        $private = new PrivateKey(Secret::of(SignedVectorsTest::pem()));
        $sign = static fn(Signer $signer): array => $signer->sign('', self::at());
        self::refused(UnsignedReason::WrongKey, self::shared(Vendor::GitHub, $private), $sign);
        self::refused(UnsignedReason::WrongKey, self::shared(Vendor::Discord), $sign);
        $own = self::signed(self::shared(Vendor::Discord, $private), $sign);
        self::assertSame(['x-signature-ed25519', 'x-signature-timestamp'], array_keys($own));
        self::refused(
            UnsignedReason::NoKeyId,
            self::shared(Vendor::StandardWebhooksAsymmetric, $private),
            static fn(Signer $signer): array => $signer->sign('', self::at(), 'msg_1'),
        );
    }

    public function testAPrivateKeyThatCannotBeReadIsRefusedWhenItIsMade(): void
    {
        $pem = SignedVectorsTest::pem();
        $der = explode("\n", $pem)[1];
        $sign = static fn(Signer $signer): array => $signer->sign('', self::at());
        foreach ([
            '',
            "junk\n{$pem}",
            $pem . $pem,
            str_replace($der, "{$der}!", $pem),
            str_replace($der, '', $pem),
            str_replace($der, 'AAAA', $pem),
            // The same bytes, written with a bit set that the padding drops.
            str_replace($der, "{$der}AB==", $pem),
            str_replace('PRIVATE KEY', 'RSA PRIVATE KEY', $pem),
            "-----BEGIN PRIVATE KEY-----\n-----END PRIVATE KEY-----\n-----END PRIVATE KEY-----",
        ] as $written) {
            try {
                new PrivateKey(Secret::named('SIGNING_KEY', $written));
                self::fail("{$written} was read");
            } catch (KeyError $error) {
                self::assertSame('SIGNING_KEY', $error->secretName);
                self::assertStringNotContainsString('PRIVATE', $error->getMessage());
            }
        }
        // A key of another kind is read, and is refused when it signs, as the Rust crate refuses it.
        $ec = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']);
        self::assertNotFalse($ec);
        self::assertTrue(openssl_pkey_export($ec, $other));
        self::assertIsString($other);
        self::refused(
            UnsignedReason::UnusableKey,
            self::shared(Vendor::Discord, new PrivateKey(Secret::of($other))),
            $sign,
        );
        $spaced = "\n  " . str_replace("\n", "\n\t", trim($pem)) . "\r\n";
        self::assertSame(
            self::signed(self::shared(Vendor::Discord, new PrivateKey(Secret::of($pem))), $sign),
            self::signed(self::shared(Vendor::Discord, new PrivateKey(Secret::of($spaced))), $sign),
        );
    }

    public function testAKeyTheSchemeCannotReadIsRefused(): void
    {
        foreach (['', 'whsec_not base64!'] as $secret) {
            self::refused(
                UnsignedReason::UnusableKey,
                self::shared(Vendor::StandardWebhooks, Secret::of($secret)),
                static fn(Signer $signer): array => $signer->sign('', self::at(), 'msg_1'),
            );
        }
    }

    public function testAnIdThatCannotBeSignedIsRefused(): void
    {
        foreach ([null, '', 'a.b'] as $id) {
            self::refused(
                UnsignedReason::NoId,
                self::shared(Vendor::StandardWebhooks),
                static fn(Signer $signer): array => $signer->sign('', self::at(), $id),
            );
        }
        $written = self::signed(
            self::shared(Vendor::StandardWebhooks, Secret::of('whsec_c2VjcmV0')),
            static fn(Signer $signer): array => $signer->sign('', self::at(), 'msg_1'),
        );
        self::assertSame(['webhook-signature', 'webhook-timestamp', 'webhook-id'], array_keys($written));
        self::assertSame('msg_1', $written['webhook-id']);
        // A scheme that signs no id writes none.
        self::assertSame(
            ['x-hub-signature-256'],
            array_keys(new Signer(Vendor::GitHub, Secret::of('k'))->sign('', self::at(), 'msg_1')),
        );
    }

    public function testAnIdAKeyIdOrASchemeNoHeaderCanHoldIsRefusedAndOneItCanIsWritten(): void
    {
        $standard = self::shared(Vendor::StandardWebhooks, Secret::of('whsec_c2VjcmV0'));
        foreach (["msg_1\r\nx-injected: 1", "msg_1\n", "\rmsg_1", "msg\x001", ' msg_1', "msg_1\t", 'msg_é'] as $id) {
            self::refused(
                UnsignedReason::Unwritable,
                $standard,
                static fn(Signer $signer): array => $signer->sign('{}', self::at(), $id),
            );
        }
        self::refused(
            UnsignedReason::NoId,
            $standard,
            static fn(Signer $signer): array => $signer->sign('{}', self::at(), "a.b\n"),
        );
        foreach (['msg 1', "msg\t1"] as $id) {
            $sign = static fn(Signer $signer): array => $signer->sign('{}', self::at(), $id);
            $written = self::signed($standard, $sign);
            self::assertSame($id, $written['webhook-id']);
        }
        $sent = new Sent('POST', 'https://hooks.example/sms');
        self::refused(
            UnsignedReason::Unwritable,
            self::shared(Vendor::Twilio, new Key(Secret::of(self::SECRET), "k1\r\nx-injected: 1")),
            static fn(Signer $signer): array => $signer->sign('a=1', self::at(), sent: $sent),
        );
        // An id that the header of settings would read as settings of its own.
        foreach (['k1,algorithm=HMAC_SHA1', 'k1=k2', ',', '='] as $id) {
            self::refused(
                UnsignedReason::Unwritable,
                self::shared(Vendor::Twilio, new Key(Secret::of(self::SECRET), $id)),
                static fn(Signer $signer): array => $signer->sign('a=1', self::at(), sent: $sent),
            );
        }
        foreach ([
            Scheme::body("x-signature\r\nx-injected"),
            Scheme::body('x signature'),
            Scheme::body('x-signature', "sha256=\n"),
            Scheme::body('x-signature', ' sha256='),
            Scheme::stamped("x-signature\n"),
            Scheme::stamped('x-signature', "v1\r\nx-injected: 1"),
        ] as $scheme) {
            self::refused(
                UnsignedReason::Unwritable,
                self::shared($scheme),
                static fn(Signer $signer): array => $signer->sign('a=1', self::at()),
            );
        }
    }

    public function testASchemeThatSignsTheAddressNeedsIt(): void
    {
        self::refused(
            UnsignedReason::Unaddressed,
            self::shared(Vendor::Twilio),
            static fn(Signer $signer): array => $signer->sign('a=1', self::at()),
        );
        $sent = new Sent('POST', 'https://hooks.example/sms');
        $headers = self::signed(
            self::shared(Vendor::Twilio),
            static fn(Signer $signer): array => $signer->sign('a=1', self::at(), sent: $sent),
        );
        $verified = new Verifier(
            Vendor::Twilio,
            Secret::of(self::SECRET),
        )->verify($headers, 'a=1', $sent, self::at());
        self::assertSame(Proof::Signed, $verified->proof);
    }

    public function testATwilioKeyWithAnIdIsNamedAndSignsWithSha256(): void
    {
        $key = new Key(Secret::of(self::SECRET), 'webhooks_sharedkey_1');
        $sent = new Sent('POST', 'https://hooks.example/sms');
        $headers = self::signed(
            self::shared(Vendor::Twilio, $key),
            static fn(Signer $signer): array => $signer->sign('a=1', self::at(), sent: $sent),
        );
        self::assertSame(
            'key=webhooks_sharedkey_1,algorithm=HMAC_SHA256',
            $headers['x-twilio-webhooks-signature-settings'],
        );
        self::assertSame(
            Proof::Signed,
            new Verifier(Vendor::Twilio, $key)->verify($headers, 'a=1', $sent, self::at())->proof,
        );
    }

    public function testATimeBefore1970IsWrittenByNoScheme(): void
    {
        $before = static fn(Signer $signer): array => $signer->sign('', new DateTimeImmutable('@-1'));
        self::refused(UnsignedReason::Time, self::shared(Vendor::Stripe), $before);
        self::refused(
            UnsignedReason::Time,
            self::shared(Vendor::HubSpot),
            static fn(Signer $signer): array => $signer->sign(
                '',
                new DateTimeImmutable('@-0.001'),
                sent: new Sent('POST', 'https://a.example/'),
            ),
        );
        self::assertCount(1, new Signer(Vendor::GitHub, Secret::of('k'))->sign('', new DateTimeImmutable('@-1')));
        // However little of a second a time is short of 1970, and a millisecond is not rounded up.
        foreach (['@-0.5', '@-0.000001'] as $short) {
            self::refused(
                UnsignedReason::Time,
                self::shared(Vendor::Stripe),
                static fn(Signer $signer): array => $signer->sign('', new DateTimeImmutable($short)),
            );
        }
        $sent = new Sent('POST', 'https://a.example/');
        $headers = self::signed(
            self::shared(Vendor::HubSpot),
            static fn(Signer $signer): array => $signer->sign(
                '',
                new DateTimeImmutable('@1800000000.9999'),
                sent: $sent,
            ),
        );
        self::assertSame('1800000000999', $headers['x-hubspot-request-timestamp']);
        // Left out, the time is this moment.
        $now = new Signer(Vendor::Stripe, Secret::of('k'))->sign('');
        self::assertMatchesRegularExpression('/^t=\d+,/', $now['stripe-signature']);
    }

    public function testEachRefusalHasAKindAndASentence(): void
    {
        $messages = [];
        foreach (UnsignedReason::cases() as $reason) {
            $unsigned = new Unsigned($reason);
            self::assertSame($reason, $unsigned->reason);
            $messages[] = $unsigned->getMessage();
        }
        self::assertCount(10, array_unique($messages));
        self::assertSame('label', UnsignedReason::Label->value);
    }

    public function testNothingShowsTheKey(): void
    {
        $private = new PrivateKey(Secret::of(SignedVectorsTest::pem()), 'ep_1');
        foreach ([
            print_r($private, true),
            var_export($private, true),
            json_encode($private),
            serialize($private->pem->name),
        ] as $shown) {
            self::assertIsString($shown);
            self::assertStringNotContainsString('PRIVATE', $shown);
        }
        try {
            new PrivateKey(Secret::of(SignedVectorsTest::pem() . 'junk'));
            self::fail('the key was read');
        } catch (KeyError $error) {
            self::assertStringNotContainsString('PRIVATE', (string) $error);
        }
    }
}
