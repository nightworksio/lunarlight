<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Tests;

use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\PublicKey;
use Lunarlight\ActivityPub\SigningKey;
use Lunarlight\Secret\Secret;
use OpenSSLAsymmetricKey;
use PHPUnit\Framework\TestCase;

final class KeysTest extends TestCase
{
    private const string MESSAGE = 'date: Fri, 15 Jan 2027 08:00:00 GMT';

    /** `der` armoured as PEM under `label`. */
    private static function pem(string $label, string $der): string
    {
        return "-----BEGIN {$label}-----\n" . chunk_split(base64_encode($der), 64, "\n") . "-----END {$label}-----\n";
    }

    private static function url(string $bytes): string
    {
        return rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=');
    }

    /** `bytes`, a number OpenSSL wrote without its leading zeros, as a field of `length` bytes. */
    private static function padded(string $bytes, int $length): string
    {
        return str_pad($bytes, $length, "\0", STR_PAD_LEFT);
    }

    /**
     * A new OpenSSL key of `options`.
     *
     * @param array<string, int|string> $options
     */
    private static function made(array $options): OpenSSLAsymmetricKey
    {
        $key = openssl_pkey_new($options);
        self::assertInstanceOf(OpenSSLAsymmetricKey::class, $key);

        return $key;
    }

    /**
     * A key pair: its PKCS #8 and SPKI PEM, and its private JWK.
     *
     * @return array{string, string, string}
     */
    private static function pair(string $kind, int $bits = 2048): array
    {
        if ($kind === 'ed25519') {
            $seed = random_bytes(32);
            $public = sodium_crypto_sign_publickey(sodium_crypto_sign_seed_keypair($seed));

            return [
                self::pem('PRIVATE KEY', hex2bin('302e020100300506032b657004220420') . $seed),
                self::pem('PUBLIC KEY', hex2bin('302a300506032b6570032100') . $public),
                (string) json_encode(
                    ['kty' => 'OKP', 'crv' => 'Ed25519', 'd' => self::url($seed), 'x' => self::url($public)],
                ),
            ];
        }
        $key = $kind === 'rsa'
            ? self::made(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => $bits])
            : self::made(
                [
                    'private_key_type' => OPENSSL_KEYTYPE_EC,
                    'curve_name' => $kind === 'ec_p256' ? 'prime256v1' : 'secp384r1',
                ],
            );
        self::assertTrue(openssl_pkey_export($key, $private));
        self::assertIsString($private);
        $details = openssl_pkey_get_details($key);
        self::assertIsArray($details);
        self::assertIsString($details['key']);
        if ($kind === 'rsa') {
            $numbers = $details['rsa'];
            self::assertIsArray($numbers);
            $jwk = ['kty' => 'RSA'];
            foreach ([
                'n' => 'n',
                'e' => 'e',
                'd' => 'd',
                'p' => 'p',
                'q' => 'q',
                'dp' => 'dmp1',
                'dq' => 'dmq1',
                'qi' => 'iqmp',
            ] as $name => $held) {
                self::assertIsString($numbers[$held]);
                $jwk[$name] = self::url($numbers[$held]);
            }
        } else {
            $numbers = $details['ec'];
            self::assertIsArray($numbers);
            self::assertIsString($numbers['x']);
            self::assertIsString($numbers['y']);
            self::assertIsString($numbers['d']);
            $length = $kind === 'ec_p256' ? 32 : 48;
            $jwk = [
                'kty' => 'EC',
                'crv' => $kind === 'ec_p256' ? 'P-256' : 'P-384',
                'x' => self::url(self::padded($numbers['x'], $length)),
                'y' => self::url(self::padded($numbers['y'], $length)),
                'd' => self::url(self::padded($numbers['d'], $length)),
            ];
        }

        return [$private, $details['key'], (string) json_encode($jwk)];
    }

    /** The kind of refusal reading `text` with `read` meets, or `read` where it is read. */
    private static function refusal(string $text, bool $jwk = false): string
    {
        try {
            $jwk ? SigningKey::fromJwk(Secret::of($text)) : SigningKey::fromPem(Secret::of($text));

            return 'read';
        } catch (ActivityPubError $refused) {
            return $refused->kind;
        }
    }

    public function testAKeyOfEveryKindSignsAndItsPublicKeyChecksWhatItSigns(): void
    {
        foreach (['rsa' => 2048, 'ed25519' => 256, 'ec_p256' => 256, 'ec_p384' => 384] as $kind => $bits) {
            [$private, $public, $jwk] = self::pair($kind);
            $key = SigningKey::fromPem(Secret::of($private));
            $fromJwk = SigningKey::fromJwk(Secret::of($jwk));
            self::assertSame([$kind, $kind], [$key->kind(), $fromJwk->kind()]);
            $publicKey = PublicKey::fromPem($public);
            self::assertSame([$kind, $bits], [$publicKey->kind(), $publicKey->bits()]);
            foreach ([$key, $fromJwk] as $signer) {
                $signature = $signer->sign(self::MESSAGE);
                self::assertTrue($publicKey->verifies(self::MESSAGE, $signature), $kind);
                self::assertFalse($publicKey->verifies(substr(self::MESSAGE, 1), $signature), $kind);
            }
            self::assertSame(['kind' => $kind], $key->__debugInfo());
        }
    }

    public function testAnRsaKeyIsReadFromPkcs1TooAndAnEcKeyFromSec1(): void
    {
        $rsa = self::made(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => 2048]);
        $details = openssl_pkey_get_details($rsa);
        self::assertIsArray($details);
        self::assertIsString($details['key']);
        $spki = base64_decode(implode('', \array_slice(explode("\n", trim($details['key'])), 1, -1)), true);
        self::assertIsString($spki);
        // The SPKI of a 2048-bit key holds its PKCS #1 key after 24 bytes of header.
        self::assertSame('rsa', PublicKey::fromPem(self::pem('RSA PUBLIC KEY', substr($spki, 24)))->kind());
        self::assertTrue(openssl_pkey_export($rsa, $private));
        self::assertIsString($private);
        $pkcs8 = base64_decode(implode('', \array_slice(explode("\n", trim($private)), 1, -1)), true);
        self::assertIsString($pkcs8);
        // The PKCS #8 of a 2048-bit key holds its PKCS #1 key after 26 bytes of header.
        self::assertSame(
            'rsa',
            SigningKey::fromPem(Secret::of(self::pem('RSA PRIVATE KEY', substr($pkcs8, 26))))->kind(),
        );

        $ec = self::made(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']);
        $numbers = openssl_pkey_get_details($ec)['ec'] ?? null;
        self::assertIsArray($numbers);
        self::assertIsString($numbers['x']);
        self::assertIsString($numbers['y']);
        self::assertIsString($numbers['d']);
        $sec1 = hex2bin('30770201010420') . self::padded($numbers['d'], 32)
            . hex2bin('a00a06082a8648ce3d030107a144034200') . "\x04"
            . self::padded($numbers['x'], 32) . self::padded($numbers['y'], 32);
        self::assertSame('ec_p256', SigningKey::fromPem(Secret::of(self::pem('EC PRIVATE KEY', $sec1)))->kind());
    }

    public function testWhatIsNoPrivateKeyThatSignsADeliveryIsRefused(): void
    {
        self::assertSame('bad_key', self::refusal('no PEM'));
        self::assertSame('bad_key', self::refusal(self::pem('CERTIFICATE', "\x30\0")));
        self::assertSame('bad_key', self::refusal(self::pem('PRIVATE KEY', "\x30\0")));
        self::assertSame('bad_key', self::refusal(self::pem('EC PRIVATE KEY', "\x30\0")));
        // A key that is read, of a private number of zero and a point not on the curve, which OpenSSL opens no key of.
        $zero = hex2bin('30770201010420') . str_repeat("\0", 32) . hex2bin('a00a06082a8648ce3d030107a144034200')
            . "\x04" . str_repeat("\x01", 64);
        self::assertSame('bad_key', self::refusal(self::pem('EC PRIVATE KEY', $zero)));
        [$small, , $smallJwk] = self::pair('rsa', 1024);
        self::assertSame('crypto', self::refusal($small));
        self::assertSame('crypto', self::refusal($smallJwk, jwk: true));
        self::assertSame('bad_key', self::refusal('{', jwk: true));
        self::assertSame('bad_key', self::refusal('null', jwk: true));
        self::assertSame('bad_key', self::refusal('{"kty":"oct","k":"AA"}', jwk: true));
        self::assertSame('bad_key', self::refusal('{"kty":"OKP","crv":"X25519"}', jwk: true));
        self::assertSame('bad_key', self::refusal('{"kty":"OKP","crv":"Ed25519","x":"AA","d":"AA"}', jwk: true));
        self::assertSame('bad_key', self::refusal('{"kty":"EC","crv":"P-521"}', jwk: true));
        // An RSA key with none of its numbers is no key that is read.
        self::assertSame('bad_key', self::refusal('{"kty":"RSA"}', jwk: true));
    }

    public function testWhatOpenSslNotesOfAKeyIsLeftForNoOneToRead(): void
    {
        while (openssl_error_string() !== false) {
            // What an earlier test left.
        }
        // A key of a private number of zero and a point not on the curve, which OpenSSL notes it opens no key of.
        $zero = hex2bin('30770201010420') . str_repeat("\0", 32) . hex2bin('a00a06082a8648ce3d030107a144034200')
            . "\x04" . str_repeat("\x01", 64);
        self::assertSame('bad_key', self::refusal(self::pem('EC PRIVATE KEY', $zero)));
        self::assertFalse(openssl_error_string());
        // A public key of a point not on P-256, which OpenSSL notes it opens no key of.
        $offCurve = hex2bin('3059301306072a8648ce3d020106082a8648ce3d030107034200') . "\x04" . str_repeat("\x01", 64);
        self::assertFalse(
            PublicKey::fromPem(self::pem('PUBLIC KEY', $offCurve))->verifies('a', "\x30\x06\x02\x01\x01\x02\x01\x01"),
        );
        self::assertFalse(openssl_error_string());
    }

    public function testAKeyCannotBeSerialisedOrPrinted(): void
    {
        [, , $jwk] = self::pair('ed25519');
        $key = SigningKey::fromJwk(Secret::of($jwk));
        $private = json_decode($jwk, true);
        self::assertIsArray($private);
        self::assertIsString($private['d']);
        self::assertStringNotContainsString($private['d'], print_r($key, true));
        try {
            serialize($key);
            self::fail('it is serialised');
        } catch (ActivityPubError $refused) {
            self::assertSame('bad_key', $refused->kind);
        }
        $this->expectException(ActivityPubError::class);
        unserialize('O:' . \strlen(SigningKey::class) . ':"' . SigningKey::class . '":0:{}');
    }

    public function testAPublicKeyTheLibraryWouldRefuseIsRefusedAndASignatureNotInItsFormIsNone(): void
    {
        try {
            PublicKey::fromPem('no PEM');
            self::fail('read');
        } catch (ActivityPubError $refused) {
            self::assertSame('bad_key', $refused->kind);
        }
        [, $small] = self::pair('rsa', 1024);
        try {
            PublicKey::fromPem($small)->verifies('a', 'a');
            self::fail('verified');
        } catch (ActivityPubError $refused) {
            self::assertSame('crypto', $refused->kind);
        }
        // A modulus of 2048 bits with an even exponent is read, and no signature is checked with it.
        $even = "\x30\x82\x01\x08\x02\x82\x01\x01\x00" . str_repeat("\xFF", 256) . "\x02\x01\x04";
        try {
            PublicKey::fromPem(self::pem('RSA PUBLIC KEY', $even))->verifies('a', 'a');
            self::fail('verified');
        } catch (ActivityPubError $refused) {
            self::assertSame('crypto', $refused->kind);
        }
        [, $ec] = self::pair('ec_p384');
        self::assertFalse(PublicKey::fromPem($ec)->verifies('a', 'a'));
        [, $ed] = self::pair('ed25519');
        $key = PublicKey::fromPem($ed);
        self::assertFalse($key->verifies('a', str_repeat("\0", 64)));
        self::assertFalse($key->verifies('a', str_repeat("\0", 63)));
    }

    public function testAnMlDsaKeyIsReadAndNoDeliveryIsCheckedWithIt(): void
    {
        $pem = __DIR__ . '/../../../../crates/lunarlight-crypto/fixtures/ml-dsa-44-spki.pem';
        $key = PublicKey::fromPem((string) file_get_contents($pem));
        self::assertSame('ml_dsa_44', $key->kind());
        try {
            $key->verifies('m', str_repeat("\0", 2420));
            self::fail('a delivery was checked with an ML-DSA key');
        } catch (ActivityPubError $refused) {
            self::assertSame('algorithm', $refused->kind);
        }
    }
}
