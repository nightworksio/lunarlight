<?php

declare(strict_types=1);

namespace Lunarlight\CryptoRustCrypto\Tests;

use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\CryptoRustCrypto\Ed25519;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;

final class Ed25519Test extends TestCase
{
    /** An Ed25519 key as PKCS#8, version 0. */
    private const string PKCS8 = 'MC4CAQAwBQYDK2VwBCIEINTuctv5E1hK1bbY8fdp+K06/nwoy/HU++CXqI9EdVhC';

    public function testItSignsAndVerifiesStrictly(): void
    {
        $key = PrivateKey::fromPkcs8(Secret::of((string) base64_decode(self::PKCS8, true)));
        $signature = Ed25519::signed($key, 'the message');
        self::assertIsString($signature);
        $seed = substr((string) base64_decode(self::PKCS8, true), -32);
        self::assertNotSame('', $seed);
        $pair = sodium_crypto_sign_seed_keypair($seed);
        $public = PublicKey::ed25519(sodium_crypto_sign_publickey($pair));
        self::assertTrue(Ed25519::verifies($public, 'the message', $signature));
        self::assertFalse(Ed25519::verifies($public, 'another message', $signature));
        self::assertFalse(Ed25519::verifies($public, 'the message', substr($signature, 1)));
        self::assertFalse(Ed25519::verifies(PublicKey::rsa("\1", "\1"), 'the message', $signature));

        // The identity, which every signature of the identity's scalar fits.
        $identity = "\1" . str_repeat("\0", 31);
        self::assertTrue(Ed25519::weak($identity));
        self::assertTrue(Ed25519::weak("\1" . str_repeat("\0", 30) . "\x80"));
        self::assertFalse(Ed25519::weak(sodium_crypto_sign_publickey($pair)));
        self::assertFalse(Ed25519::weak($identity . "\0"));
        self::assertFalse(Ed25519::weak(substr($identity, 0, 31)));
        // A point of order 8, its sign set: the sign is the top bit of the last byte alone.
        $eighth = (string) hex2bin('26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05');
        self::assertTrue(Ed25519::weak($eighth));
        $eighth[31] = "\x85";
        self::assertTrue(Ed25519::weak($eighth));
        self::assertFalse(
            Ed25519::verifies(PublicKey::ed25519($identity), 'the message', $identity . str_repeat("\0", 32)),
        );
        self::assertFalse(Ed25519::verifies($public, 'the message', $identity . substr($signature, 32)));
    }

    public function testAKeyOfAnotherKindSignsNothing(): void
    {
        $made = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']);
        self::assertNotFalse($made);
        self::assertTrue(openssl_pkey_export($made, $pem));
        self::assertIsString($pem);

        self::assertNull(Ed25519::signed(PrivateKey::fromPem(Secret::of($pem)), 'the message'));
    }
}
