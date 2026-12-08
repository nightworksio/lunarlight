<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Tests;

use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\Curve;
use Lunarlight\Crypto\Internal\Der;
use Lunarlight\Crypto\Internal\Pem;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;

/**
 * What a key is read at the edges of: the most bytes each reader takes, the lengths DER spells
 * one way alone, and each part of a structure a key is refused for though the rest of it is a key.
 */
final class EdgeTest extends TestCase
{
    /** An Ed25519 public key in PEM, as `openssl pkey -pubout` writes it. */
    private const string PEM_BODY = 'MCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=';

    /** What `read` throws, by its kind, or nothing where it reads. */
    private static function refused(callable $read): ?string
    {
        try {
            $read();
        } catch (KeyError $error) {
            return $error->kind;
        }

        return null;
    }

    private static function sequence(string ...$parts): string
    {
        return Der::write(Der::SEQUENCE, implode('', $parts));
    }

    /** The PKCS#8 key of `algorithm`, the version 0, whose own structure is `key`. */
    private static function pkcs8(string $algorithm, string $key): string
    {
        return self::sequence("\x02\x01\x00", $algorithm, Der::write(Der::OCTET_STRING, $key));
    }

    /** A PKCS#1 key of two primes whose numbers are 1, with the modulus and the exponent given. */
    private static function pkcs1(string $modulus = "\x02\x01\x01", string $exponent = "\x02\x01\x01"): string
    {
        return self::sequence("\x02\x01\x00", $modulus, $exponent, str_repeat("\x02\x01\x01", 6));
    }

    /** An RFC 5915 key on P-256 whose private value is 32 bytes, with `more` after it. */
    private static function ecKey(string ...$more): string
    {
        return self::sequence("\x02\x01\x01", Der::write(Der::OCTET_STRING, str_repeat("\1", 32)), ...$more);
    }

    public function testBase64UrlRefusesACharacterNoBase64Has(): void
    {
        self::assertNull(Base64Url::decoded('AA!A'));
    }

    public function testEachReaderTakesItsMostBytesAndNoMore(): void
    {
        $most = PublicKey::MOST_KEY_BYTES;
        self::assertSame(
            'encoding',
            self::refused(static fn(): PublicKey => PublicKey::fromSpki(str_repeat("\0", $most))),
        );
        self::assertSame(
            'encoding',
            self::refused(static fn(): PublicKey => PublicKey::fromPkcs1(str_repeat("\0", $most))),
        );
        self::assertSame(
            'armour',
            self::refused(static fn(): PublicKey => PublicKey::fromPem(str_repeat(' ', PublicKey::MOST_TEXT_BYTES))),
        );
        self::assertSame(
            'encoding',
            self::refused(static fn(): PrivateKey => PrivateKey::fromPkcs8(Secret::of(str_repeat("\0", $most)))),
        );
        self::assertSame(
            'encoding',
            self::refused(static fn(): PrivateKey => PrivateKey::fromPkcs1(Secret::of(str_repeat("\0", $most)))),
        );
        self::assertSame(
            'armour',
            self::refused(
                static fn(): PrivateKey => PrivateKey::fromPem(Secret::of(str_repeat(' ', PublicKey::MOST_TEXT_BYTES))),
            ),
        );
        $okp = json_encode(
            ['kty' => 'OKP', 'crv' => 'Ed25519', 'x' => Base64Url::encoded(str_repeat("\1", 32))],
            JSON_THROW_ON_ERROR,
        );
        self::assertSame(KeyKind::Ed25519, Jwk::read(str_pad($okp, PublicKey::MOST_TEXT_BYTES))->kind());
    }

    public function testAPkcs1KeyIsReadThroughBeforeItIsWrittenIntoPkcs8(): void
    {
        // Version 2, at the most bytes: written into PKCS#8 it would be too large, and it is
        // refused for what it is first.
        $filler = PublicKey::MOST_KEY_BYTES - 4 - 3 - 4;
        $der = self::sequence("\x02\x01\x02", Der::write(Der::OCTET_STRING, str_repeat("\0", $filler)));
        self::assertSame(PublicKey::MOST_KEY_BYTES, \strlen($der));
        self::assertSame('encoding', self::refused(static fn(): PrivateKey => PrivateKey::fromPkcs1(Secret::of($der))));
    }

    public function testALengthIsReadInItsOneSpelling(): void
    {
        // A modulus of 123 bytes and an exponent: 128 bytes of content, which a length of one
        // byte cannot say.
        $numbers = Der::write(Der::INTEGER, str_repeat("\x7F", 123)) . "\x02\x01\x03";
        self::assertSame(128, \strlen($numbers));
        self::assertSame(983, PublicKey::fromPkcs1("\x30\x81\x80{$numbers}")->bits());
        self::assertSame(
            'encoding',
            self::refused(static fn(): PublicKey => PublicKey::fromPkcs1("\x30\x80{$numbers}")),
        );
        self::assertSame(
            'encoding',
            self::refused(static fn(): PublicKey => PublicKey::fromPkcs1("\x30\x82\x00\x80{$numbers}")),
        );

        // Four bytes of length say as much as 4 GiB, and are read; five are not.
        $content = str_repeat("\1", 0x100_0000);
        self::assertSame($content, new Der("\x04\x84\x01\x00\x00\x00{$content}")->element(Der::OCTET_STRING));
        self::assertNull(new Der("\x04\x85\x00\x01\x00\x00\x00{$content}")->element(Der::OCTET_STRING));
    }

    public function testAnIntegerWithItsFirstBitSetIsNegative(): void
    {
        self::assertSame(
            'encoding',
            self::refused(static fn(): PublicKey => PublicKey::fromPkcs1("\x30\x06\x02\x01\x80\x02\x01\x03")),
        );
        self::assertSame(
            'encoding',
            self::refused(
                static fn(): PrivateKey => PrivateKey::fromPkcs1(Secret::of(self::pkcs1(modulus: "\x02\x01\x80"))),
            ),
        );
        self::assertSame(
            'encoding',
            self::refused(
                static fn(): PrivateKey => PrivateKey::fromPkcs1(Secret::of(self::pkcs1(exponent: "\x02\x01\x80"))),
            ),
        );
        self::assertSame(KeyKind::Rsa, PrivateKey::fromPkcs1(Secret::of(self::pkcs1()))->kind());
    }

    public function testASec1KeyIsReadInItsOrderBeforeItsCurveIsAsked(): void
    {
        $another = "\xA0\x07\x06\x05\x2B\x81\x04\x00\x23";
        $refused = [
            'a version of 128' => self::sequence("\x02\x01\x80\x04\x01\x01{$another}"),
            'no version' => self::sequence("\x04\x01\x01{$another}"),
            'no private value' => self::sequence("\x02\x01\x01{$another}"),
        ];
        foreach ($refused as $case => $der) {
            self::assertSame(
                'encoding',
                self::refused(static fn(): PrivateKey => PrivateKey::fromSec1(Secret::of($der))),
                $case,
            );
        }
    }

    public function testAPemBlockIsReadBetweenItsOwnLines(): void
    {
        $key = PublicKey::fromPem("-----BEGIN PUBLIC KEY-----\n" . self::PEM_BODY . "\n-----END PUBLIC KEY-----");
        self::assertTrue(
            $key->equals(
                PublicKey::fromPem('-----BEGIN PUBLIC KEY-----' . self::PEM_BODY . '-----END PUBLIC KEY-----'),
            ),
        );
        foreach ([
            'no BEGIN' => 'XXXXXXXXXXXPUBLIC KEY-----' . self::PEM_BODY . '-----END PUBLIC KEY-----',
            'no dashes after END' => '-----BEGIN PUBLIC KEY-----' . self::PEM_BODY . '-----END PUBLIC KEY=====',
        ] as $case => $text) {
            self::assertSame('armour', self::refused(static fn(): PublicKey => PublicKey::fromPem($text)), $case);
        }

        $lines = explode("\n", PublicKey::rsa(str_repeat("\xFF", 256), "\1\0\1")->toPem());
        self::assertSame(64, \strlen($lines[1]));
        self::assertSame($key->toPem(), Pem::armour($key->toSpki(), Pem::PUBLIC_KEY));
    }

    public function testAJwkIsRefusedForEachPartThatIsNoKeys(): void
    {
        $ec = static fn(string $x, string $y, string ...$d): string => json_encode(
            [
                'kty' => 'EC',
                'crv' => 'P-256',
                'x' => Base64Url::encoded($x),
                'y' => Base64Url::encoded($y),
                ...array_map(Base64Url::encoded(...), $d),
            ],
            JSON_THROW_ON_ERROR,
        );
        $okp = static fn(string $d): string => json_encode(
            [
                'kty' => 'OKP',
                'crv' => 'Ed25519',
                'x' => Base64Url::encoded(str_repeat("\1", 32)),
                'd' => Base64Url::encoded($d),
            ],
            JSON_THROW_ON_ERROR,
        );
        // Too long a value is refused for its length, before a key is written of it.
        $long = str_repeat("\1", PublicKey::MOST_KEY_BYTES + 1);
        $refused = [
            'a short x and a long y' => ['invalid', $ec(str_repeat("\1", 31), str_repeat("\1", 33))],
            'a long y' => ['invalid', $ec(str_repeat("\1", 32), str_repeat("\1", 33))],
            'a long d on P-256' => ['invalid', $ec(str_repeat("\1", 32), str_repeat("\1", 32), d: $long)],
            'a long Ed25519 seed' => ['invalid', $okp($long)],
            'an RSA key of more primes with all its numbers' => [
                'unsupported',
                '{"kty":"RSA","n":"AQAB","e":"AQ","d":"AQ","p":"AQ","q":"AQ","dp":"AQ","dq":"AQ","qi":"AQ","oth":[]}',
            ],
        ];
        foreach ($refused as $case => [$kind, $json]) {
            self::assertSame($kind, self::refused(static fn(): Jwk => Jwk::read($json)), $case);
        }

        $point = "\x04" . str_repeat("\1", 32) . str_repeat("\2", 32);
        $jwk = Jwk::read($ec(substr($point, 1, 32), substr($point, 33), d: str_repeat("\3", 32)));
        $der = $jwk->private()?->exposePkcs8()->expose() ?? '';
        self::assertStringContainsString(Der::write(Der::CONTEXT_1, Der::write(Der::BIT_STRING, "\0{$point}")), $der);
    }

    public function testAnEcPointIsWrittenWithOneOfItsPrefixes(): void
    {
        self::assertSame(
            'invalid',
            self::refused(static fn(): PublicKey => PublicKey::ec(Curve::P256, "\x05" . str_repeat("\1", 32))),
        );
        self::assertSame(
            'invalid',
            self::refused(static fn(): PublicKey => PublicKey::ec(Curve::P256, "\x04" . str_repeat("\1", 32))),
        );
    }

    public function testASubjectPublicKeyInfoIsRefusedForItsAlgorithmAlone(): void
    {
        $rsa = Der::oid(Der::RSA_ENCRYPTION);
        $key = Der::write(Der::BIT_STRING, "\0" . "\x30\x06\x02\x01\x0B\x02\x01\x03");
        self::assertSame(
            'encoding',
            self::refused(
                static fn(): PublicKey => PublicKey::fromSpki(
                    self::sequence(self::sequence($rsa, "\x05\x01\x00"), $key),
                ),
            ),
        );
        self::assertTrue(
            PublicKey::fromSpki(
                self::sequence(self::sequence($rsa, "\x05\x00"), $key),
            )->equals(PublicKey::rsa("\x0B", "\x03")),
        );
        $point = Der::write(Der::BIT_STRING, "\0");
        self::assertSame(
            'encoding',
            self::refused(
                static fn(): PublicKey => PublicKey::fromSpki(
                    self::sequence(self::sequence(Der::oid(Der::EC_PUBLIC_KEY)), $point),
                ),
            ),
        );
    }

    public function testTwoKeysOfAKindAreTheSameKeyOnlyWithTheSameNumbers(): void
    {
        self::assertFalse(PublicKey::ed25519(str_repeat("\1", 32))->equals(PublicKey::ed25519(str_repeat("\2", 32))));
        self::assertTrue(PublicKey::ed25519(str_repeat("\1", 32))->equals(PublicKey::ed25519(str_repeat("\1", 32))));
    }

    public function testAPkcs8KeyIsRefusedForEachPartThatIsNoKeys(): void
    {
        $rsa = Der::oid(Der::RSA_ENCRYPTION);
        $ec = self::sequence(Der::oid(Der::EC_PUBLIC_KEY), Der::oid(Der::P256));
        $refused = [
            'RSA with parameters of a byte' => [
                'encoding',
                self::pkcs8(self::sequence($rsa, "\x05\x01\x00"), self::pkcs1()),
            ],
            'EC with more after its curve' => [
                'encoding',
                self::pkcs8(
                    self::sequence(Der::oid(Der::EC_PUBLIC_KEY), Der::oid(Der::P256), "\x05\x00"),
                    self::ecKey(),
                ),
            ],
            'EC with no private value' => ['encoding', self::pkcs8($ec, "\x30\x03\x02\x01\x01")],
            'EC naming another curve inside' => [
                'invalid',
                self::pkcs8($ec, self::ecKey(Der::write(Der::CONTEXT_0, Der::oid(Der::P384)))),
            ],
        ];
        foreach ($refused as $case => [$kind, $der]) {
            self::assertSame(
                $kind,
                self::refused(static fn(): PrivateKey => PrivateKey::fromPkcs8(Secret::of($der))),
                $case,
            );
        }
        self::assertSame(
            KeyKind::Rsa,
            PrivateKey::fromPkcs8(Secret::of(self::pkcs8(self::sequence($rsa), self::pkcs1())))->kind(),
        );
        self::assertSame(KeyKind::EcP256, PrivateKey::fromPkcs8(Secret::of(self::pkcs8($ec, self::ecKey())))->kind());
    }

    public function testAPkcs1KeyIsWrittenIntoPkcs8AsOpensslWritesIt(): void
    {
        $made = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => 2048]);
        self::assertNotFalse($made);
        $pem = '';
        self::assertTrue(openssl_pkey_export($made, $pem));
        self::assertIsString($pem);
        $pkcs8 = PrivateKey::fromPem(Secret::of($pem))->exposePkcs8()->expose();
        // The key OpenSSL writes is PKCS#8 around PKCS#1, whose structure is the last element.
        $pkcs1 = substr($pkcs8, 26);
        self::assertSame($pkcs8, PrivateKey::fromPkcs1(Secret::of($pkcs1))->exposePkcs8()->expose());
    }

    public function testAKeyIsShownByItsKindAndTheNameOfItsSecret(): void
    {
        $key = PrivateKey::fromPkcs1(Secret::named('SIGNING_KEY', self::pkcs1()));
        self::assertSame(['kind' => 'rsa', 'der' => '[REDACTED:SIGNING_KEY]'], $key->__debugInfo());
        self::assertSame(
            ['secret' => '[REDACTED:HMAC_KEY]'],
            SharedKey::of(Secret::named('HMAC_KEY', 'hunter2'))->__debugInfo(),
        );
    }
}
