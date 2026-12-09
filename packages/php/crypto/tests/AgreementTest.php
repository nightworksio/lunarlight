<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Tests;

use LogicException;
use Lunarlight\Crypto\AgreementPrivateKey;
use Lunarlight\Crypto\AgreementPublicKey;
use Lunarlight\Crypto\AuthSecret;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\Coding;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\Reason;
use Lunarlight\Crypto\Subscription;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\RustConstants;
use PHPUnit\Framework\TestCase;

final class AgreementTest extends TestCase
{
    /** The browser's public key and authentication secret of RFC 8291, section 5. */
    private const string RECEIVER = 'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkN'
        . 'toIAiw4';

    private const string AUTH = 'BTBZMqHH6r4Tts7J_aSIgg';

    /** The browser's private key of the same section. */
    private const string RECEIVER_PRIVATE = 'q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94';

    private static function refusal(callable $read): KeyError
    {
        try {
            $read();
        } catch (KeyError $error) {
            return $error;
        }
        self::fail('it was read');
    }

    public function testAPublicKeyIsAnUncompressedPoint(): void
    {
        $key = AgreementPublicKey::fromBase64url(self::RECEIVER);
        self::assertSame(self::RECEIVER, $key->base64url());
        self::assertSame("\x04", $key->bytes[0]);
        self::assertEquals($key, AgreementPublicKey::of($key->bytes));
        $refused = [
            [Reason::Invalid, static fn() => AgreementPublicKey::of(str_repeat("\x04", 64))],
            [Reason::Unsupported, static fn() => AgreementPublicKey::of(str_repeat("\x02", 65))],
            [Reason::Encoding, static fn() => AgreementPublicKey::fromBase64url(self::RECEIVER . '=')],
            [Reason::Encoding, static fn() => AgreementPublicKey::fromBase64url(' ' . self::RECEIVER)],
        ];
        foreach ($refused as [$reason, $read]) {
            self::assertSame($reason, self::refusal($read)->reason);
        }
    }

    public function testAPrivateKeyAndAnAuthSecretShowTheirNameAlone(): void
    {
        $key = AgreementPrivateKey::fromBase64url(Secret::named('PUSH_KEY', self::RECEIVER_PRIVATE));
        self::assertSame('PUSH_KEY', $key->name());
        self::assertSame(32, \strlen($key->secret()->expose()));
        self::assertSame('[REDACTED:PUSH_KEY]', (string) $key);
        self::assertSame('"[REDACTED:PUSH_KEY]"', json_encode($key));
        self::assertSame(['secret' => '[REDACTED:PUSH_KEY]'], $key->__debugInfo());
        self::assertStringNotContainsString(self::RECEIVER_PRIVATE, print_r($key, true));
        $auth = AuthSecret::of(Secret::of(str_repeat("\1", 16)));
        self::assertNull($auth->name());
        self::assertSame('[REDACTED]', (string) $auth);
        self::assertNull(AgreementPrivateKey::fromBase64url(Secret::of(self::RECEIVER_PRIVATE))->name());
        self::assertSame(
            $key->secret()->expose(),
            AgreementPrivateKey::of(Secret::of($key->secret()->expose()))->secret()->expose(),
        );
    }

    public function testAKeyOrASecretOfAnotherLengthOrSpellingIsRefusedByItsName(): void
    {
        foreach ([31, 33] as $length) {
            $secret = Secret::named('K', str_repeat("\1", $length));
            $error = self::refusal(static fn() => AgreementPrivateKey::of($secret));
            self::assertSame([Reason::Invalid, 'K'], [$error->reason, $error->secretName]);
        }
        $error = self::refusal(static fn() => AuthSecret::fromBase64url(Secret::named('AUTH', 'BTBZ+qHH')));
        self::assertSame([Reason::Encoding, 'AUTH'], [$error->reason, $error->secretName]);
        $error = self::refusal(static fn() => AuthSecret::fromBase64url(Secret::named('AUTH', 'BTBZ')));
        self::assertSame([Reason::Invalid, 'AUTH'], [$error->reason, $error->secretName]);
    }

    public function testASubscriptionIsReadFromWhatThePushApiHandsOut(): void
    {
        $read = Subscription::fromBase64url(self::RECEIVER, Secret::named('AUTH', self::AUTH));
        self::assertSame(self::RECEIVER, $read->public->base64url());
        self::assertSame('AUTH', $read->auth->name());
        self::assertSame(Base64Url::decoded(self::AUTH), $read->auth->secret()->expose());
        self::assertSame('AUTH', $read->auth->secret()->name);
        self::assertStringNotContainsString(self::AUTH, print_r($read, true));
    }

    public function testASecretKeyIsNeverSerialised(): void
    {
        $this->expectException(LogicException::class);
        serialize(AuthSecret::fromBase64url(Secret::of(self::AUTH)));
    }

    public function testASecretKeyIsNeverUnserialised(): void
    {
        $this->expectException(LogicException::class);
        AuthSecret::fromBase64url(Secret::of(self::AUTH))->__unserialize([]);
    }

    public function testEachFailureNamesItsKindAndTheSecret(): void
    {
        $error = new CryptoError(Failure::Unsealed, 'PUSH_KEY');
        self::assertSame(['unsealed', 'PUSH_KEY'], [$error->kind, $error->secretName]);
        self::assertSame(
            'what was sealed under the key PUSH_KEY cannot be opened: it was sealed under another key, '
                . 'for another purpose or bound to other data, or changed since',
            $error->getMessage(),
        );
        self::assertSame(
            'the key is refused here: its size, or a number in it, is not one this implementation signs, verifies, '
                . 'agrees or seals with',
            new CryptoError(Failure::Refused)->getMessage(),
        );
        self::assertSame(
            'a body is coded in records of at least 18 bytes, under a key id of at most 255 bytes',
            new CryptoError(Failure::Uncodable)->getMessage(),
        );
        self::assertSame(
            'nothing can be sealed under the key here',
            new CryptoError(Failure::Unsealable)->getMessage(),
        );
        self::assertSame(
            'the value is longer than the 3993 bytes it may have to be sealed',
            new CryptoError(Failure::TooLong)->getMessage(),
        );
    }

    /** The bounds of the coding are the crate's, so no implementation writes past what another reads. */
    public function testTheBoundsOfTheCodingAreTheCrates(): void
    {
        $push = 'crates/lunarlight-crypto/src/push.rs';
        foreach ([
            'SALT_LENGTH' => Coding::SALT_LENGTH,
            'FEWEST_RECORD_BYTES' => Coding::FEWEST_RECORD_BYTES,
            'PUSH_RECORD_SIZE' => Coding::PUSH_RECORD_SIZE,
            'MOST_PUSH_BYTES' => Coding::MOST_PUSH_BYTES,
            'AUTH_LENGTH' => AuthSecret::LENGTH,
        ] as $name => $value) {
            self::assertSame([$value], RustConstants::in($push, $name), $name);
        }
    }
}
