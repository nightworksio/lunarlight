<?php

declare(strict_types=1);

namespace Lunarlight\CryptoRustCrypto\Tests;

use Lunarlight\Crypto\AgreementPrivateKey;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Crypto\Subscription;
use Lunarlight\CryptoRustCrypto\Agreement;
use Lunarlight\CryptoRustCrypto\Internal\Ecdh;
use Lunarlight\CryptoRustCrypto\Push;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class PushTest extends TestCase
{
    /** The browser's key pair and authentication secret of RFC 8291, section 5. */
    private const string RECEIVER = 'q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94';

    private const string AUTH = 'BTBZMqHH6r4Tts7J_aSIgg';

    private static function receiver(): AgreementPrivateKey
    {
        return AgreementPrivateKey::fromBase64url(Secret::named('RECEIVER', self::RECEIVER));
    }

    private static function subscription(): Subscription
    {
        return new Subscription(Agreement::agreementPublic(self::receiver()), self::auth());
    }

    private static function auth(): \Lunarlight\Crypto\AuthSecret
    {
        return \Lunarlight\Crypto\AuthSecret::fromBase64url(Secret::named('AUTH', self::AUTH));
    }

    private static function failure(callable $sealing): CryptoError
    {
        try {
            $sealing();
        } catch (CryptoError $error) {
            return $error;
        }
        self::fail('it was done');
    }

    public function testAMessageSealedWithTheHostsBytesOpensForItsBrowserAlone(): void
    {
        $sealed = Push::sealedPush(self::subscription(), 'wake', 20);
        self::assertSame(86 + 4 + 1 + 20 + 16, \strlen($sealed));
        self::assertNotSame($sealed, Push::sealedPush(self::subscription(), 'wake', 20));
        self::assertSame('wake', Push::openedPush(self::receiver(), self::auth(), $sealed)->expose());
        $key = SharedKey::of(Secret::of('keying material'));
        $coded = Push::sealedCoded($key, 25, 'a1', str_repeat('x', 40));
        self::assertSame(str_repeat('x', 40), Push::openedCoded($key, $coded)->expose());
    }

    public function testASourceThatGivesTooFewBytesOrThrowsSealsNothing(): void
    {
        foreach ([static fn(int $count): string => str_repeat("\1", $count - 1), static function (): string {
            throw new RuntimeException('no bytes');
        }] as $random) {
            $error = self::failure(static fn() => Push::sealedPush(self::subscription(), 'x', 0, $random));
            self::assertSame([Failure::Unsealable, 'AUTH'], [$error->failure, $error->secretName]);
        }
    }

    public function testWhatTheCodingCannotWriteIsRefused(): void
    {
        $tooLong = self::failure(static fn() => Push::sealedPush(self::subscription(), 'x', -1));
        self::assertSame(Failure::TooLong, $tooLong->failure);
        $tooLong = self::failure(static fn() => Push::sealedPush(self::subscription(), 'x', PHP_INT_MAX));
        self::assertSame(Failure::TooLong, $tooLong->failure);
        $key = SharedKey::of(Secret::named('IKM', 'keying material'));
        // Refused as a coding before a byte is asked for, of a source that has none.
        $none = static fn(int $count): string => '';
        foreach ([[17, ''], [0x1_0000_0000, ''], [18, str_repeat('i', 256)]] as [$recordSize, $keyId]) {
            $error = self::failure(static fn() => Push::sealedCoded($key, $recordSize, $keyId, 'x', $none));
            self::assertSame([Failure::Uncodable, null], [$error->failure, $error->secretName]);
        }
        $error = self::failure(static fn() => Push::sealedCoded($key, 18, '', 'x', $none));
        self::assertSame([Failure::Unsealable, 'IKM'], [$error->failure, $error->secretName]);
        self::assertSame(21 + 255 + 17, \strlen(Push::sealedCoded($key, 0xFFFF_FFFF, str_repeat('i', 255), '')));
    }

    public function testAScalarOfTheCurveIsNotZeroAndBelowItsOrder(): void
    {
        self::assertTrue(Ecdh::takes(str_repeat("\0", 31) . "\1"));
        self::assertFalse(Ecdh::takes(str_repeat("\0", 32)));
        self::assertFalse(Ecdh::takes(str_repeat("\xff", 32)));
        self::assertFalse(Ecdh::takes(str_repeat("\1", 31)));
        self::assertNull(Ecdh::private(str_repeat("\0", 32)));
        self::assertNull(Ecdh::public(str_repeat("\4", 65)));
        $error = self::failure(static fn() => Agreement::agreementPublic(
            AgreementPrivateKey::of(Secret::named('ZERO', str_repeat("\0", 32))),
        ));
        self::assertSame([Failure::Refused, 'ZERO'], [$error->failure, $error->secretName]);
        self::assertFalse(openssl_error_string(), 'a point OpenSSL refused left nothing queued');
    }
}
