<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Tests;

use LogicException;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\Curve;
use Lunarlight\Crypto\Der;
use Lunarlight\Crypto\Internal\Pem;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\Reason;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class KeyTest extends TestCase
{
    /** RFC 8037's key, appendix A. */
    private const string SEED = 'nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A';

    private const string X = '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo';

    /** RFC 8410's key, section 10.3, as PKCS#8. */
    private const string PKCS8 = 'MC4CAQAwBQYDK2VwBCIEINTuctv5E1hK1bbY8fdp+K06/nwoy/HU++CXqI9EdVhC';

    private static function okp(string ...$more): string
    {
        return json_encode(['kty' => 'OKP', 'crv' => 'Ed25519', 'x' => self::X, ...$more], JSON_THROW_ON_ERROR);
    }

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

    public function testAnAlgorithmIsNamedAsJwsAndHttpMessageSignaturesNameIt(): void
    {
        self::assertSame(Algorithm::Ed25519, Algorithm::fromJws('Ed25519'));
        self::assertSame(Algorithm::Ed25519, Algorithm::fromJws('EdDSA'));
        self::assertNull(Algorithm::fromJws('eddsa'));
        $jws = array_values(array_filter(
            array_map(static fn(Algorithm $algorithm): ?string => $algorithm->jws(), Algorithm::cases()),
            static fn(?string $name): bool => $name !== null,
        ));
        self::assertSame(
            [
                'HS256', 'HS384', 'HS512', 'RS256', 'RS384', 'RS512', 'PS256', 'PS384', 'PS512', 'ES256', 'ES384',
                'EdDSA',
            ],
            $jws,
        );
        foreach (Algorithm::cases() as $algorithm) {
            $name = $algorithm->jws();
            self::assertSame($name === null ? null : $algorithm, $name === null ? null : Algorithm::fromJws($name));
            self::assertSame($name ?? $algorithm->name(), $algorithm->name());
        }
        $unnamed = array_map(
            static fn(Algorithm $algorithm): string => $algorithm->name(),
            array_values(array_filter(
                Algorithm::cases(),
                static fn(Algorithm $algorithm): bool => $algorithm->jws() === null,
            )),
        );
        self::assertSame(['RS1', 'ES384 on P-256', 'ES256 on P-384', 'ML-DSA-44', 'ML-DSA-65', 'ML-DSA-87'], $unnamed);
        foreach ($unnamed as $name) {
            self::assertNull(Algorithm::fromJws($name));
        }
        $named = [];
        foreach (Algorithm::cases() as $algorithm) {
            $http = $algorithm->http();
            if ($http !== null) {
                self::assertSame($algorithm, Algorithm::fromHttp($http));
                $named[] = $http;
            }
        }
        self::assertSame(
            ['hmac-sha256', 'rsa-v1_5-sha256', 'rsa-pss-sha512', 'ecdsa-p256-sha256', 'ecdsa-p384-sha384', 'ed25519'],
            $named,
        );
        self::assertNull(Algorithm::fromHttp('rsa-pss-sha256'));
    }

    public function testAnAlgorithmCoseRegistersIsNumberedAsItNumbersIt(): void
    {
        $numbered = [];
        foreach (Algorithm::cases() as $algorithm) {
            $number = $algorithm->cose();
            if ($number !== null) {
                self::assertSame($algorithm, Algorithm::fromCose($number));
                $numbered[] = $number;
            }
        }
        self::assertSame([5, 6, 7, -257, -258, -259, -65535, -37, -38, -39, -7, -35, -8, -48, -49, -50], $numbered);
        self::assertSame(
            [Algorithm::EcdsaP256Sha256, Algorithm::EcdsaP384Sha384, Algorithm::Ed25519],
            [Algorithm::fromCose(-9), Algorithm::fromCose(-51), Algorithm::fromCose(-19)],
        );
        foreach ([0, -1, -36, -47, -52, -260, -65534, 1, 4, 8] as $number) {
            self::assertNull(Algorithm::fromCose($number));
        }
        self::assertSame(
            [Algorithm::RsaPkcs1Sha1, Algorithm::MlDsa44, Algorithm::MlDsa65, Algorithm::MlDsa87],
            array_values(array_filter(
                Algorithm::cases(),
                static fn(Algorithm $algorithm): bool => !$algorithm->signs(),
            )),
        );
    }

    public function testAnAlgorithmTakesOneKindOfKeyAndHashesWithOneHash(): void
    {
        $kinds = array_map(static fn(Algorithm $algorithm): string => $algorithm->key()->name(), Algorithm::cases());
        self::assertSame(
            [
                'shared', 'shared', 'shared', 'rsa', 'rsa', 'rsa', 'rsa', 'rsa', 'rsa', 'rsa', 'ec_p256', 'ec_p256',
                'ec_p384', 'ec_p384', 'ed25519', 'ml_dsa_44', 'ml_dsa_65', 'ml_dsa_87',
            ],
            $kinds,
        );
        $hashes = array_map(static fn(Algorithm $algorithm): string => $algorithm->hash(), Algorithm::cases());
        self::assertSame(
            [
                'sha256', 'sha384', 'sha512', 'sha256', 'sha384', 'sha512', 'sha1', 'sha256', 'sha384', 'sha512',
                'sha256', 'sha384', 'sha256', 'sha384', 'sha512', 'shake256', 'shake256', 'shake256',
            ],
            $hashes,
        );
        self::assertTrue(Algorithm::EcdsaP384Sha256->fits(KeyKind::EcP384));
        self::assertFalse(Algorithm::MlDsa44->fits(KeyKind::MlDsa65));
        self::assertSame([1312, 1952, 2592, null], array_map(
            static fn(KeyKind $kind): ?int => $kind->mlDsaLength(),
            [KeyKind::MlDsa44, KeyKind::MlDsa65, KeyKind::MlDsa87, KeyKind::Ed25519],
        ));
        self::assertTrue(Algorithm::EcdsaP384Sha384->fits(KeyKind::EcP384));
        self::assertFalse(Algorithm::EcdsaP384Sha384->fits(KeyKind::EcP256));
    }

    public function testAKindNamesItsCurve(): void
    {
        self::assertSame(KeyKind::EcP256, KeyKind::ec(Curve::P256));
        self::assertSame(KeyKind::EcP384, KeyKind::ec(Curve::P384));
        self::assertSame(Curve::P384, KeyKind::EcP384->curve());
        self::assertSame(Curve::P256, KeyKind::EcP256->curve());
        self::assertNull(KeyKind::Rsa->curve());
        $described = array_map(static fn(KeyKind $kind): string => $kind->described(), KeyKind::cases());
        self::assertSame(
            [
                'a shared secret', 'an RSA key', 'an EC key on P-256', 'an EC key on P-384', 'an Ed25519 key',
                'an ML-DSA-44 key', 'an ML-DSA-65 key', 'an ML-DSA-87 key',
            ],
            $described,
        );
        self::assertSame('P-384', Curve::P384->jwk());
        self::assertSame(96, Curve::P384->signatureLength());
    }

    public function testBase64UrlIsReadInTheOneSpellingAnEncoderWrites(): void
    {
        self::assertSame('-_8', Base64Url::encoded("\xFB\xFF"));
        self::assertSame("\xFB\xFF", Base64Url::decoded('-_8'));
        self::assertSame('', Base64Url::decoded(''));
        foreach (['-_8=', '+/8', '-_9', 'A', 'AA A', "AA\n"] as $written) {
            self::assertNull(Base64Url::decoded($written), $written);
        }
    }

    public function testAnErrorSaysWhyAndNamesTheSecretButNeverTheKey(): void
    {
        $error = new KeyError(Reason::Armour, 'SIGNING_KEY');
        self::assertSame('armour', $error->kind);
        self::assertSame(Reason::Armour, $error->reason);
        self::assertSame(
            'the key SIGNING_KEY cannot be read: it is not one PEM block of a key, with nothing around it but '
                . 'whitespace',
            $error->getMessage(),
        );
        self::assertSame(
            'the key cannot be read: it is larger than a key is read',
            new KeyError(Reason::TooLarge)->getMessage(),
        );
        $says = array_map(static fn(Reason $reason): string => $reason->says(), Reason::cases());
        self::assertCount(6, array_unique($says));
        self::assertSame(
            ['armour', 'encoding', 'json', 'unsupported', 'invalid', 'too_large'],
            array_map(static fn(Reason $reason): string => $reason->kind(), Reason::cases()),
        );

        try {
            PrivateKey::fromPem(Secret::named('SIGNING_KEY', 'no key'));
            self::fail('read');
        } catch (KeyError $refused) {
            self::assertSame('SIGNING_KEY', $refused->secretName);
            self::assertStringNotContainsString('no key', $refused->getMessage());
        }
    }

    public function testAPrivateKeyIsNeverShown(): void
    {
        $key = PrivateKey::fromPkcs8(Secret::named('SIGNING_KEY', (string) base64_decode(self::PKCS8, true)));
        $seed = substr((string) base64_decode(self::PKCS8, true), -32);
        foreach ([
            (string) $key,
            json_encode($key, JSON_THROW_ON_ERROR),
            print_r($key, true),
            var_export($key, true),
            self::dumped($key),
        ] as $shown) {
            self::assertStringNotContainsString($seed, $shown);
            self::assertStringNotContainsString(base64_encode($seed), $shown);
        }
        self::assertSame('[REDACTED:SIGNING_KEY]', (string) $key);
        self::assertSame('"[REDACTED:SIGNING_KEY]"', json_encode($key, JSON_THROW_ON_ERROR));
        self::assertStringContainsString('ed25519', print_r($key, true));
        self::assertSame('SIGNING_KEY', $key->name());
        self::assertSame('SIGNING_KEY', $key->toPem()->name);
        self::assertNull(PrivateKey::fromPkcs8(Secret::of((string) base64_decode(self::PKCS8, true)))->toPem()->name);

        $this->expectException(LogicException::class);
        serialize($key);
    }

    public function testAPrivateKeyIsNotMadeFromASerialisedText(): void
    {
        $this->expectException(LogicException::class);
        unserialize('O:28:"Lunarlight\Crypto\PrivateKey":0:{}');
    }

    public function testASharedKeyIsNeverShownAndIsNeverEmpty(): void
    {
        $key = SharedKey::of(Secret::named('HMAC_KEY', 'hunter2'));
        foreach ([
            (string) $key,
            json_encode($key, JSON_THROW_ON_ERROR),
            print_r($key, true),
            var_export($key, true),
            self::dumped($key),
        ] as $shown) {
            self::assertStringNotContainsString('hunter2', $shown);
        }
        self::assertSame('[REDACTED:HMAC_KEY]', (string) $key);
        self::assertSame('"[REDACTED:HMAC_KEY]"', json_encode($key, JSON_THROW_ON_ERROR));
        self::assertSame('HMAC_KEY', $key->name());
        self::assertSame('hunter2', $key->secret()->expose());
        self::assertSame('invalid', self::refused(static fn(): SharedKey => SharedKey::of(Secret::of(''))));
        try {
            SharedKey::of(Secret::named('EMPTY', ''));
        } catch (KeyError $error) {
            self::assertSame('EMPTY', $error->secretName);
        }

        $this->expectException(LogicException::class);
        serialize($key);
    }

    public function testASharedKeyIsNotMadeFromASerialisedText(): void
    {
        $this->expectException(LogicException::class);
        unserialize('O:27:"Lunarlight\Crypto\SharedKey":0:{}');
    }

    public function testAJwkWithAPrivateKeyShowsItsKindAndNeverItsKey(): void
    {
        $jwk = Jwk::readSecret(Secret::named('JWK', self::okp(d: self::SEED)));
        $seed = (string) Base64Url::decoded(self::SEED);
        foreach ([
            print_r($jwk, true),
            var_export($jwk, true),
            self::dumped($jwk),
            json_encode($jwk, JSON_THROW_ON_ERROR),
        ] as $shown) {
            self::assertStringNotContainsString(self::SEED, $shown);
            self::assertStringNotContainsString($seed, $shown);
        }
        self::assertSame('JWK', $jwk->private()?->name());
        self::assertSame($jwk->private(), $jwk->signing());
        self::assertSame($jwk->public(), $jwk->verifying());
        self::assertNull($jwk->shared());
        self::assertSame(KeyKind::Ed25519, $jwk->kind());
    }

    public function testAJwkSaysWhatItIsFor(): void
    {
        $jwk = Jwk::read(self::okp(kid: 'one', alg: 'EdDSA', use: 'sig'));
        self::assertSame('one', $jwk->id());
        self::assertSame('EdDSA', $jwk->algorithm());
        self::assertSame('sig', $jwk->usage());
        self::assertNull($jwk->private());
        self::assertNull($jwk->signing());
        self::assertTrue($jwk->fits(Algorithm::Ed25519));
        self::assertFalse($jwk->fits(Algorithm::EcdsaP256Sha256));
        self::assertTrue(Jwk::read(self::okp(alg: 'Ed25519'))->fits(Algorithm::Ed25519));
        self::assertFalse(Jwk::read(self::okp(alg: 'RS256'))->fits(Algorithm::Ed25519));
        self::assertFalse(Jwk::read(self::okp(use: 'enc'))->fits(Algorithm::Ed25519));
        self::assertTrue(Jwk::read(self::okp())->fits(Algorithm::Ed25519));
        self::assertNull(Jwk::read(self::okp())->id());

        $shared = Jwk::readSecret(Secret::named('HMAC', '{"kty":"oct","k":"aHVudGVyMg"}'));
        self::assertSame(KeyKind::Shared, $shared->kind());
        self::assertSame('hunter2', $shared->shared()?->secret()->expose());
        self::assertSame('HMAC', $shared->shared()->name());
        self::assertSame($shared->shared(), $shared->signing());
        self::assertSame($shared->shared(), $shared->verifying());
        self::assertNull($shared->public());
        self::assertTrue($shared->fits(Algorithm::HmacSha384));
    }

    /** @return array<string, array{string, string}> */
    public static function refusedJwks(): array
    {
        $okp = ['kty' => 'OKP', 'crv' => 'Ed25519', 'x' => self::X];

        return [
            'no object' => ['json', '[]'],
            'no JSON' => ['json', '{'],
            'no UTF-8' => ['json', "{\"kty\":\"oct\",\"k\":\"\xFF\"}"],
            'a lone surrogate' => ['json', '{"kty":"oct","k":"AA","kid":"\ud800"}'],
            'too deep' => ['json', '{"kty":"oct","k":"AA","x":' . str_repeat('[', 128) . str_repeat(']', 128) . '}'],
            'a kid that is no text' => ['json', json_encode([...$okp, 'kid' => 1], JSON_THROW_ON_ERROR)],
            'an alg that is null' => ['json', json_encode([...$okp, 'alg' => null], JSON_THROW_ON_ERROR)],
            'a use that is no text' => ['json', json_encode([...$okp, 'use' => []], JSON_THROW_ON_ERROR)],
            'no type' => ['json', '{"x":"AA"}'],
            'another type' => ['unsupported', '{"kty":"oops"}'],
            'no curve' => ['json', '{"kty":"OKP","x":"AA"}'],
            'X25519' => ['unsupported', '{"kty":"OKP","crv":"X25519","x":"AA"}'],
            'a short x' => ['invalid', '{"kty":"OKP","crv":"Ed25519","x":"AA"}'],
            'x not base64url' => ['encoding', '{"kty":"OKP","crv":"Ed25519","x":"A+"}'],
            'a short seed' => ['invalid', json_encode([...$okp, 'd' => 'AA'], JSON_THROW_ON_ERROR)],
            'an EC key without a curve' => ['json', '{"kty":"EC","x":"AA","y":"AA"}'],
            'an EC key on P-521' => ['unsupported', '{"kty":"EC","crv":"P-521","x":"AA","y":"AA"}'],
            'an EC key without y' => ['json', '{"kty":"EC","crv":"P-256","x":"AA"}'],
            'an EC key with a short y' => [
                'invalid',
                json_encode(
                    ['kty' => 'EC', 'crv' => 'P-256', 'x' => Base64Url::encoded(str_repeat("\1", 32)), 'y' => 'AA'],
                    JSON_THROW_ON_ERROR,
                ),
            ],
            'an EC key with a short d' => [
                'invalid',
                json_encode(
                    [
                        'kty' => 'EC',
                        'crv' => 'P-256',
                        'x' => Base64Url::encoded(str_repeat("\1", 32)),
                        'y' => Base64Url::encoded(str_repeat("\1", 32)),
                        'd' => 'AA',
                    ],
                    JSON_THROW_ON_ERROR,
                ),
            ],
            'an empty secret' => ['invalid', '{"kty":"oct","k":""}'],
            'a secret that is no text' => ['json', '{"kty":"oct","k":1}'],
            'an RSA key without e' => ['json', '{"kty":"RSA","n":"AQ"}'],
            'an RSA key of more primes' => ['unsupported', '{"kty":"RSA","n":"AQAB","e":"AQ","d":"AQ","oth":[]}'],
            'an RSA key with a prime not base64url' => [
                'encoding',
                '{"kty":"RSA","n":"AQAB","e":"AQ","d":"AQ","p":"=","q":"AQ","dp":"AQ","dq":"AQ","qi":"AQ"}',
            ],
            'an RSA key without its last number' => [
                'unsupported',
                '{"kty":"RSA","n":"AQAB","e":"AQ","d":"AQ","p":"AQ","q":"AQ","dp":"AQ","dq":"AQ"}',
            ],
            'an RSA key with a zero modulus' => ['invalid', '{"kty":"RSA","n":"AA","e":"AQ"}'],
            'too long' => ['too_large', str_pad(self::okp(), PublicKey::MOST_TEXT_BYTES + 1)],
        ];
    }

    #[DataProvider('refusedJwks')]
    public function testAJwkThatIsNoKeyIsRefused(string $kind, string $json): void
    {
        self::assertSame($kind, self::refused(static fn(): Jwk => Jwk::read($json)));
        try {
            Jwk::readSecret(Secret::named('JWK', $json));
        } catch (KeyError $error) {
            self::assertSame('JWK', $error->secretName);
        }
    }

    public function testAJwkOfAnRsaKeyWithZerosForItsNumbersIsReadAsPkcs1WritesThem(): void
    {
        $jwk = Jwk::read('{"kty":"RSA","n":"AQAB","e":"AQ","d":"","p":"AA","q":"AQ","dp":"AQ","dq":"AQ","qi":"AQ"}');
        self::assertSame(KeyKind::Rsa, $jwk->private()?->kind());
        self::assertSame(17, $jwk->public()?->bits());
    }

    public function testAPublicKeyIsReadInEveryFormAndRefusedWhereItIsNone(): void
    {
        self::assertSame('invalid', self::refused(static fn(): PublicKey => PublicKey::ed25519('short')));
        self::assertSame(
            'too_large',
            self::refused(static fn(): PublicKey => PublicKey::rsa(str_repeat("\1", 2049), "\1")),
        );
        self::assertSame(16384, PublicKey::rsa("\0\0" . str_repeat("\xFF", 2048), "\0\1")->bits());
        self::assertSame('invalid', self::refused(static fn(): PublicKey => PublicKey::rsa("\1", "\1\1")));
        self::assertSame('invalid', self::refused(static fn(): PublicKey => PublicKey::rsa("\1", "\0")));
        self::assertSame(
            'unsupported',
            self::refused(static fn(): PublicKey => PublicKey::ec(Curve::P256, "\x02" . str_repeat("\1", 32))),
        );
        self::assertSame(
            'unsupported',
            self::refused(static fn(): PublicKey => PublicKey::ec(Curve::P256, "\x03" . str_repeat("\1", 32))),
        );
        self::assertSame(
            'invalid',
            self::refused(static fn(): PublicKey => PublicKey::ec(Curve::P256, "\x02" . str_repeat("\1", 31))),
        );
        self::assertSame('invalid', self::refused(static fn(): PublicKey => PublicKey::ec(Curve::P256, '')));
        self::assertSame(
            'invalid',
            self::refused(static fn(): PublicKey => PublicKey::ec(Curve::P256, "\x04" . str_repeat("\1", 63))),
        );
        self::assertSame(
            'too_large',
            self::refused(
                static fn(): PublicKey => PublicKey::fromSpki(str_repeat("\0", PublicKey::MOST_KEY_BYTES + 1)),
            ),
        );
        self::assertSame(
            'too_large',
            self::refused(
                static fn(): PublicKey => PublicKey::fromPkcs1(str_repeat("\0", PublicKey::MOST_KEY_BYTES + 1)),
            ),
        );
        self::assertSame(
            'too_large',
            self::refused(
                static fn(): PublicKey => PublicKey::fromPem(str_repeat(' ', PublicKey::MOST_TEXT_BYTES + 1)),
            ),
        );

        $ed25519 = PublicKey::ed25519((string) Base64Url::decoded(self::X));
        self::assertSame(['kind' => 'ed25519', 'key' => (string) Base64Url::decoded(self::X)], $ed25519->material());
        self::assertNull($ed25519->toPkcs1());
        self::assertSame(['kind' => 'ed25519', 'bits' => 256], $ed25519->__debugInfo());
        self::assertFalse($ed25519->equals(PublicKey::rsa("\1", "\1")));

        $point = "\x04" . str_repeat("\1", 48) . str_repeat("\2", 48);
        $ec = PublicKey::ec(Curve::P384, $point);
        self::assertSame(['kind' => 'ec', 'curve' => Curve::P384, 'point' => $point], $ec->material());
        self::assertSame(384, $ec->bits());
        self::assertSame(
            ['kind' => 'rsa', 'modulus' => "\1\0", 'exponent' => "\3"],
            PublicKey::rsa("\0\1\0", "\0\3")->material(),
        );
    }

    /** @return array<string, array{string, string}> */
    public static function refusedSpkis(): array
    {
        $ed25519 = "\x30\x05\x06\x03\x2B\x65\x70";
        $key = "\x03\x21\x00" . str_repeat("\1", 32);

        return [
            'a byte after it' => ['encoding', "\x30\x2A{$ed25519}{$key}\0"],
            'a key with unused bits' => ['encoding', "\x30\x2A{$ed25519}\x03\x21\x01" . str_repeat("\1", 32)],
            'parameters to Ed25519' => ['encoding', "\x30\x2C\x30\x07\x06\x03\x2B\x65\x70\x05\x00{$key}"],
            'a byte after the key' => ['encoding', "\x30\x2C{$ed25519}{$key}\x05\x00"],
            'no algorithm' => ['encoding', "\x30\x23{$key}"],
            'no object identifier' => ['encoding', "\x30\x2A\x30\x05\x05\x03\x2B\x65\x70{$key}"],
            'RSA with parameters that are not NULL' => [
                'encoding',
                "\x30\x13\x30\x0F\x06\x09\x2A\x86\x48\x86\xF7\x0D\x01\x01\x01\x05\x02\0\0\x03\x00",
            ],
            'RSA with more after its parameters' => [
                'encoding',
                "\x30\x14\x30\x0F\x06\x09\x2A\x86\x48\x86\xF7\x0D\x01\x01\x01\x05\x00\x05\x00\x03\x01\x00",
            ],
            'EC without a curve' => ['encoding', "\x30\x0D\x30\x09\x06\x07\x2A\x86\x48\xCE\x3D\x02\x01\x03\x00"],
            'EC with more after its curve' => [
                'encoding',
                "\x30\x17\x30\x12\x06\x07\x2A\x86\x48\xCE\x3D\x02\x01\x06\x05\x2B\x81\x04\x00\x22\x05\x00\x03\x01\x00",
            ],
            'EC on another curve' => [
                'unsupported',
                "\x30\x15\x30\x10\x06\x07\x2A\x86\x48\xCE\x3D\x02\x01\x06\x05\x2B\x81\x04\x00\x23\x03\x01\x00",
            ],
            'a long-form length below 128' => ['encoding', "\x30\x81\x2A{$ed25519}{$key}"],
            'a length of five bytes' => ['encoding', "\x30\x85\x00\x00\x00\x00\x2A{$ed25519}{$key}"],
            'a length with a zero in front' => ['encoding', "\x30\x82\x00\x80"],
            'an indefinite length' => ['encoding', "\x30\x80{$ed25519}{$key}\0\0"],
            'a tag of more than a byte' => ['encoding', "\x3F\x01\x00"],
            'a length past the end' => ['encoding', "\x30\x82\x01\x00{$ed25519}"],
            'a length that is cut' => ['encoding', "\x30\x82\x01"],
            'one byte' => ['encoding', "\x30"],
        ];
    }

    #[DataProvider('refusedSpkis')]
    public function testASubjectPublicKeyInfoThatIsNoneIsRefused(string $kind, string $der): void
    {
        self::assertSame($kind, self::refused(static fn(): PublicKey => PublicKey::fromSpki($der)));
    }

    public function testASubjectPublicKeyInfoOfRsaWithoutParametersIsTheSameKey(): void
    {
        $pkcs1 = "\x30\x06\x02\x01\x0B\x02\x01\x03";
        $without = "\x30\x18\x30\x0B\x06\x09\x2A\x86\x48\x86\xF7\x0D\x01\x01\x01\x03\x09\x00{$pkcs1}";
        $key = PublicKey::fromSpki($without);
        self::assertTrue($key->equals(PublicKey::rsa("\x0B", "\x03")));
        self::assertSame(4, $key->bits());
        self::assertSame('encoding', self::refused(static fn(): PublicKey => PublicKey::fromPkcs1("{$pkcs1}\0")));
        self::assertSame(
            'encoding',
            self::refused(static fn(): PublicKey => PublicKey::fromPkcs1("\x30\x03\x02\x01\x0B")),
        );
        self::assertSame(
            'encoding',
            self::refused(
                static fn(): PublicKey => PublicKey::fromPkcs1("\x30\x09\x02\x01\x0B\x02\x01\x03\x02\x01\x01"),
            ),
        );
        self::assertSame(
            'encoding',
            self::refused(static fn(): PublicKey => PublicKey::fromPkcs1("\x30\x07\x02\x02\x00\x0B\x02\x01\x03")),
        );
        self::assertSame(
            'encoding',
            self::refused(static fn(): PublicKey => PublicKey::fromPkcs1("\x30\x06\x02\x01\x8B\x02\x01\x03")),
        );
        self::assertSame(
            'encoding',
            self::refused(static fn(): PublicKey => PublicKey::fromPkcs1("\x30\x05\x02\x00\x02\x01\x03")),
        );
        self::assertTrue(
            PublicKey::fromPkcs1("\x30\x07\x02\x02\x00\x8B\x02\x01\x03")->equals(PublicKey::rsa("\x8B", "\x03")),
        );
    }

    /** @return array<string, array{string}> */
    public static function refusedArmour(): array
    {
        $body = "MCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=";

        return [
            'text before it' => ["a\n-----BEGIN PUBLIC KEY-----\n{$body}\n-----END PUBLIC KEY-----"],
            'text after it' => ["-----BEGIN PUBLIC KEY-----\n{$body}\n-----END PUBLIC KEY-----\na"],
            'another ending' => ["-----BEGIN PUBLIC KEY-----\n{$body}\n-----END PRIVATE KEY-----"],
            'no ending' => ["-----BEGIN PUBLIC KEY-----\n{$body}\n"],
            'an ending not closed' => ["-----BEGIN PUBLIC KEY-----\n{$body}\n-----END PUBLIC KEY"],
            'a beginning not closed' => ['-----BEGIN PUBLIC KEY'],
            'a header' => ["-----BEGIN PUBLIC KEY-----\nProc-Type: 4,ENCRYPTED\n{$body}\n-----END PUBLIC KEY-----"],
            'a block within' => ["-----BEGIN PUBLIC KEY-----\n-----\n{$body}\n-----END PUBLIC KEY-----"],
            'padding before the end' => ["-----BEGIN PUBLIC KEY-----\nAA==AAAA\n-----END PUBLIC KEY-----"],
            'a quad cut short' => ["-----BEGIN PUBLIC KEY-----\nAAA\n-----END PUBLIC KEY-----"],
            'bits left over' => ["-----BEGIN PUBLIC KEY-----\nAB==\n-----END PUBLIC KEY-----"],
            'no UTF-8' => ["-----BEGIN PUBLIC KEY-----\n\xFF\n-----END PUBLIC KEY-----"],
            'another label' => ["-----BEGIN CERTIFICATE-----\n{$body}\n-----END CERTIFICATE-----"],
            'nothing' => [''],
        ];
    }

    #[DataProvider('refusedArmour')]
    public function testAPemBlockThatIsNotOneBlockOfAKeyIsRefused(string $text): void
    {
        self::assertSame('armour', self::refused(static fn(): PublicKey => PublicKey::fromPem($text)));
    }

    public function testAPemBlockIsReadAcrossItsWhiteSpace(): void
    {
        $key = PublicKey::fromPem(
            "\u{2003}\n-----BEGIN PUBLIC KEY-----\r\n "
                . "MCowBQYDK2VwAyEA11qYAYKxCrfV\tS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=\f\n-----END PUBLIC KEY-----\u{2003}",
        );
        self::assertStringContainsString(self::X, $key->toJwk() ?? '');
        self::assertSame(
            'encoding',
            self::refused(
                static fn(): PublicKey => PublicKey::fromPem("-----BEGIN PUBLIC KEY-----\n-----END PUBLIC KEY-----"),
            ),
        );
        self::assertSame(
            "-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=\n"
                . "-----END PUBLIC KEY-----\n",
            $key->toPem(),
        );
    }

    /** @return array<string, array{string, string}> */
    public static function refusedPkcs8(): array
    {
        $sequence = static fn(string ...$parts): string => Der::write(Der::SEQUENCE, implode('', $parts));
        $octets = static fn(string $content): string => Der::write(Der::OCTET_STRING, $content);
        $version = static fn(int $version): string => "\x02\x01" . \chr($version);
        $ed25519 = $sequence(Der::oid(Der::ED25519));
        $seed = $octets($octets(str_repeat("\1", 32)));
        $ec = $sequence(Der::oid(Der::EC_PUBLIC_KEY), Der::oid(Der::P256));
        $key = static fn(string ...$parts): string => $sequence($version(0), $ec, $octets($sequence(...$parts)));
        $private = $octets("\1");

        return [
            'version 2' => ['encoding', $sequence($version(2), $ed25519, $seed)],
            'no version' => ['encoding', $sequence($ed25519, $seed)],
            'a version of two bytes' => ['encoding', $sequence("\x02\x02\x00\x00", $ed25519, $seed)],
            'no algorithm' => ['encoding', $sequence($version(0), $seed)],
            'no key' => ['encoding', $sequence($version(0), $ed25519)],
            'a byte after it' => ['encoding', $sequence($version(0), $ed25519, $seed, "\x05\x00")],
            'a public key to version 0' => ['encoding', $sequence($version(0), $ed25519, $seed, "\x81\x00")],
            'a seed of 31 bytes' => [
                'invalid',
                $sequence($version(0), $ed25519, $octets($octets(str_repeat("\1", 31)))),
            ],
            'a seed not in an octet string' => [
                'encoding',
                $sequence($version(0), $ed25519, $octets(Der::write(Der::NULL, str_repeat("\1", 32)))),
            ],
            'a seed with a byte after it' => [
                'encoding',
                $sequence($version(0), $ed25519, $octets($octets(str_repeat("\1", 32)) . "\x05\x00")),
            ],
            'parameters to Ed25519' => [
                'encoding',
                $sequence($version(0), $sequence(Der::oid(Der::ED25519), "\x05\x00"), $seed),
            ],
            'no object identifier' => [
                'encoding',
                $sequence($version(0), $sequence(Der::write(Der::NULL, Der::ED25519)), $seed),
            ],
            'X25519' => ['unsupported', $sequence($version(0), $sequence(Der::oid("\x2B\x65\x6E")), $seed)],
            'RSA with parameters that are not NULL' => [
                'encoding',
                $sequence($version(0), $sequence(Der::oid(Der::RSA_ENCRYPTION), "\x05\x02\0\0"), $octets('')),
            ],
            'RSA with more after its parameters' => [
                'encoding',
                $sequence($version(0), $sequence(Der::oid(Der::RSA_ENCRYPTION), "\x05\x00\x05\x00"), $octets('')),
            ],
            'RSA with no key' => [
                'encoding',
                $sequence($version(0), $sequence(Der::oid(Der::RSA_ENCRYPTION), "\x05\x00"), $octets('')),
            ],
            'EC without a curve' => [
                'encoding',
                $sequence($version(0), $sequence(Der::oid(Der::EC_PUBLIC_KEY)), $octets('')),
            ],
            'EC with more after its curve' => [
                'encoding',
                $sequence(
                    $version(0),
                    $sequence(Der::oid(Der::EC_PUBLIC_KEY), Der::oid(Der::P256), "\x05\x00"),
                    $octets(''),
                ),
            ],
            'EC on another curve' => [
                'unsupported',
                $sequence(
                    $version(0),
                    $sequence(Der::oid(Der::EC_PUBLIC_KEY), Der::oid("\x2B\x81\x04\x00\x23")),
                    $octets(''),
                ),
            ],
            'EC with no key' => ['encoding', $sequence($version(0), $ec, $octets(''))],
            'EC of version 0' => ['encoding', $key($version(0), $private)],
            'EC with no version' => ['encoding', $key($private)],
            'EC with no private value' => ['encoding', $key($version(1), "\x02\x01\x01")],
            'EC with a short private value' => ['invalid', $key($version(1), $private)],
            'EC naming another curve inside' => [
                'invalid',
                $key($version(1), $private, Der::write(Der::CONTEXT_0, Der::oid(Der::P384))),
            ],
            'EC naming no curve inside' => [
                'encoding',
                $key($version(1), $private, Der::write(Der::CONTEXT_0, "\x05\x00")),
            ],
            'EC naming a curve and more' => [
                'encoding',
                $key($version(1), $private, Der::write(Der::CONTEXT_0, Der::oid(Der::P256) . "\x05\x00")),
            ],
            'EC with a point not in a bit string' => [
                'encoding',
                $key($version(1), $private, Der::write(Der::CONTEXT_1, "\x05\x00")),
            ],
            'EC with a point with unused bits' => [
                'encoding',
                $key($version(1), $private, Der::write(Der::CONTEXT_1, "\x03\x02\x01\x04")),
            ],
            'EC with a point of the wrong length' => [
                'invalid',
                $key($version(1), $private, Der::write(Der::CONTEXT_1, "\x03\x02\x00\x04")),
            ],
            'EC with a byte after its point' => ['encoding', $key($version(1), $private, "\x05\x00")],
            'too large' => ['too_large', str_repeat("\0", PublicKey::MOST_KEY_BYTES + 1)],
        ];
    }

    #[DataProvider('refusedPkcs8')]
    public function testAPkcs8KeyThatIsNoneIsRefused(string $kind, string $der): void
    {
        self::assertSame($kind, self::refused(static fn(): PrivateKey => PrivateKey::fromPkcs8(Secret::of($der))));
    }

    public function testAPkcs8KeyOfVersion1IsReadWithItsAttributesAndPublicKey(): void
    {
        $algorithm = "\x30\x05\x06\x03\x2B\x65\x70";
        $seed = "\x04\x22\x04\x20" . str_repeat("\1", 32);
        foreach (["\x81\x02\x00\x01", "\xA1\x02\x03\x00", "\xA0\x00\x81\x02\x00\x01", "\xA0\x00", ''] as $more) {
            $der = Der::write(Der::SEQUENCE, "\x02\x01\x01{$algorithm}{$seed}{$more}");
            self::assertSame(KeyKind::Ed25519, PrivateKey::fromPkcs8(Secret::of($der))->kind(), bin2hex($more));
        }
        $der = Der::write(Der::SEQUENCE, "\x02\x01\x00{$algorithm}{$seed}\xA0\x00");
        self::assertSame(KeyKind::Ed25519, PrivateKey::fromPkcs8(Secret::of($der))->kind());
        try {
            PrivateKey::fromPkcs8(Secret::named('KEY', 'no key'));
        } catch (KeyError $error) {
            self::assertSame('KEY', $error->secretName);
        }
    }

    public function testAnRsaKeyIsReadFromPkcs1AndRefusedWhereItIsNone(): void
    {
        $made = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => 2048]);
        self::assertNotFalse($made);
        $details = openssl_pkey_get_details($made);
        self::assertIsArray($details);
        self::assertIsArray($details['rsa']);
        /** @var array<string, string> $rsa */
        $rsa = $details['rsa'];
        $numbers = array_map(
            static fn(string $name): string => $rsa[$name],
            ['n', 'e', 'd', 'p', 'q', 'dmp1', 'dmq1', 'iqmp'],
        );
        $pkcs1 = Der::write(Der::SEQUENCE, "\x02\x01\x00" . implode('', array_map(Der::integer(...), $numbers)));
        $key = PrivateKey::fromPkcs1(Secret::named('RSA', $pkcs1));
        self::assertSame(KeyKind::Rsa, $key->kind());
        self::assertSame('RSA', $key->name());
        $pem = Pem::armour($pkcs1, 'RSA PRIVATE KEY');
        self::assertSame($key->exposePkcs8()->expose(), PrivateKey::fromPem(Secret::of($pem))->exposePkcs8()->expose());
        $openssl = '';
        self::assertTrue(openssl_pkey_export($made, $openssl));
        self::assertIsString($openssl);
        self::assertSame(KeyKind::Rsa, PrivateKey::fromPem(Secret::of($openssl))->kind());

        $integers = implode('', array_map(Der::integer(...), $numbers));
        $refused = [
            'version 1' => ['unsupported', Der::write(Der::SEQUENCE, "\x02\x01\x01{$integers}")],
            'version 2' => ['encoding', Der::write(Der::SEQUENCE, "\x02\x01\x02{$integers}")],
            'no version' => ['encoding', Der::write(Der::SEQUENCE, $integers)],
            'a number short' => [
                'encoding',
                Der::write(
                    0x30,
                    "\x02\x01\x00" . implode('', array_map(Der::integer(...), \array_slice($numbers, 0, 7))),
                ),
            ],
            'a number more' => ['encoding', Der::write(Der::SEQUENCE, "\x02\x01\x00{$integers}\x02\x01\x01")],
            'no modulus' => ['encoding', Der::write(Der::SEQUENCE, "\x02\x01\x00\x05\x00")],
            'no exponent' => ['encoding', Der::write(Der::SEQUENCE, "\x02\x01\x00\x02\x01\x01")],
            'a modulus too long' => [
                'too_large',
                Der::write(
                    Der::SEQUENCE,
                    "\x02\x01\x00" . Der::integer(str_repeat("\1", 2049)) . str_repeat("\x02\x01\x01", 7),
                ),
            ],
            'a zero modulus' => ['invalid', Der::write(Der::SEQUENCE, "\x02\x01\x00" . str_repeat("\x02\x01\x00", 8))],
            'too large' => ['too_large', str_repeat("\0", PublicKey::MOST_KEY_BYTES + 1)],
            'no sequence' => ['encoding', "\x05\x00"],
        ];
        foreach ($refused as $case => [$kind, $der]) {
            self::assertSame(
                $kind,
                self::refused(static fn(): PrivateKey => PrivateKey::fromPkcs1(Secret::of($der))),
                $case,
            );
        }
        try {
            PrivateKey::fromPkcs1(Secret::named('RSA', 'no key'));
        } catch (KeyError $error) {
            self::assertSame('RSA', $error->secretName);
        }
    }

    public function testAnEcKeyIsReadFromSec1AndRefusedWhereItNamesNoCurve(): void
    {
        foreach (['prime256v1' => KeyKind::EcP256, 'secp384r1' => KeyKind::EcP384] as $name => $kind) {
            $made = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => $name]);
            self::assertNotFalse($made);
            $pkcs8 = '';
            self::assertTrue(openssl_pkey_export($made, $pkcs8));
            self::assertIsString($pkcs8);
            $key = PrivateKey::fromPem(Secret::named('EC', $pkcs8));
            self::assertSame($kind, $key->kind());
            $details = openssl_pkey_get_details($made);
            self::assertIsArray($details);
            self::assertIsArray($details['ec']);
            /** @var array<string, string> $ec */
            $ec = $details['ec'];
            $length = $kind->curve()?->length() ?? 0;
            $point = "\x04" . str_pad($ec['x'], $length, "\0", STR_PAD_LEFT)
                . str_pad($ec['y'], $length, "\0", STR_PAD_LEFT);
            $private = Der::write(Der::OCTET_STRING, str_pad($ec['d'], $length, "\0", STR_PAD_LEFT));
            $sec1 = Der::write(Der::SEQUENCE, "\x02\x01\x01" . $private
                . Der::write(Der::CONTEXT_0, Der::oid($kind->curve()?->oid() ?? ''))
                . Der::write(Der::CONTEXT_1, Der::write(Der::BIT_STRING, "\0{$point}")));
            self::assertSame($kind, PrivateKey::fromSec1(Secret::of($sec1))->kind());
            self::assertSame($kind, PrivateKey::fromPem(Secret::of(Pem::armour($sec1, 'EC PRIVATE KEY')))->kind());
        }
        $refused = [
            'no curve' => ['encoding', "\x30\x06\x02\x01\x01\x04\x01\x01"],
            'another curve' => ['unsupported', "\x30\x0F\x02\x01\x01\x04\x01\x01\xA0\x07\x06\x05\x2B\x81\x04\x00\x23"],
            'a curve that is no identifier' => ['encoding', "\x30\x0A\x02\x01\x01\x04\x01\x01\xA0\x02\x05\x00"],
            'no private value' => ['encoding', "\x30\x07\x02\x01\x01\xA0\x02\x05\x00"],
            'no version' => ['encoding', "\x30\x03\x04\x01\x01"],
            'no sequence' => ['encoding', "\x05\x00"],
        ];
        foreach ($refused as $case => [$kind, $der]) {
            self::assertSame(
                $kind,
                self::refused(static fn(): PrivateKey => PrivateKey::fromSec1(Secret::of($der))),
                $case,
            );
        }
        try {
            PrivateKey::fromSec1(Secret::named('EC', 'no key'));
        } catch (KeyError $error) {
            self::assertSame('EC', $error->secretName);
        }
    }

    public function testAPrivateKeyIsNotReadFromTextLongerThanAKeyIs(): void
    {
        self::assertSame(
            'too_large',
            self::refused(
                static fn(): PrivateKey => PrivateKey::fromPem(
                    Secret::of(str_repeat(' ', PublicKey::MOST_TEXT_BYTES + 1)),
                ),
            ),
        );
        self::assertSame(
            'armour',
            self::refused(
                static fn(): PrivateKey => PrivateKey::fromPem(
                    Secret::of(PublicKey::ed25519(str_repeat("\1", 32))->toPem()),
                ),
            ),
        );
    }

    public function testAnEcdsaSignatureIsWrittenInBothForms(): void
    {
        $fixed = str_repeat("\x80", 32) . str_repeat("\1", 32);
        $der = Curve::P256->signatureToDer($fixed);
        self::assertSame('3045022100' . str_repeat('80', 32) . '0220' . str_repeat('01', 32), bin2hex((string) $der));
        self::assertSame($fixed, Curve::P256->signatureFromDer((string) $der));
        self::assertNull(Curve::P384->signatureFromDer((string) $der) === $fixed ? 'same' : null);
        self::assertNull(Curve::P256->signatureToDer(substr($fixed, 1)));
    }

    public function testAnEd25519KeyExposesItsSeedAlone(): void
    {
        $der = (string) base64_decode(self::PKCS8, true);
        $seed = substr($der, -32);
        $key = PrivateKey::fromPkcs8(Secret::named('SIGNING_KEY', $der));
        $exposed = $key->exposeEd25519Seed();
        self::assertNotNull($exposed);
        self::assertSame($seed, $exposed->expose());
        self::assertSame('SIGNING_KEY', $exposed->name);
        self::assertNull(PrivateKey::fromPkcs8(Secret::of($der))->exposeEd25519Seed()?->name);

        // Version 1, which carries the public key after the seed.
        $v1 = "\x30\x31\x02\x01\x01" . substr($der, 5) . "\x81\x01\x00";
        self::assertSame($seed, PrivateKey::fromPkcs8(Secret::of($v1))->exposeEd25519Seed()?->expose());

        self::assertNull(
            (Jwk::readSecret(Secret::of(self::ecJwk()))->private() ?? throw new RuntimeException('no key'))
                ->exposeEd25519Seed(),
        );
    }

    private static function ecJwk(): string
    {
        $made = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']);
        self::assertNotFalse($made);
        $details = openssl_pkey_get_details($made);
        self::assertIsArray($details);
        self::assertIsArray($details['ec']);
        /** @var array<string, string> $ec */
        $ec = $details['ec'];
        $number = static fn(string $name): string => Base64Url::encoded(str_pad($ec[$name], 32, "\0", STR_PAD_LEFT));

        return json_encode(
            ['kty' => 'EC', 'crv' => 'P-256', 'x' => $number('x'), 'y' => $number('y'), 'd' => $number('d')],
            JSON_THROW_ON_ERROR,
        );
    }

    private static function dumped(mixed $value): string
    {
        ob_start();
        var_dump($value);

        return (string) ob_get_clean();
    }

    /** The RSA key of `bits` bits, its modulus all ones but its last byte, which is `last`. */
    private static function sized(int $bits, string $last = "\xFF", string $exponent = "\x01\x00\x01"): PublicKey
    {
        $modulus = \chr(0xFF >> ((8 - $bits % 8) % 8)) . str_repeat("\xFF", intdiv($bits + 7, 8) - 2) . $last;

        return PublicKey::rsa($modulus, $exponent);
    }

    public function testAnRsaKeyIsTakenWithinItsBoundsAlone(): void
    {
        self::assertTrue(self::sized(2048)->takes());
        self::assertTrue(self::sized(8192)->takes());
        self::assertFalse(self::sized(2047)->takes());
        self::assertFalse(self::sized(8193)->takes());
        self::assertFalse(self::sized(2048, "\xFE")->takes());
        self::assertTrue(self::sized(2048, exponent: "\x03")->takes());
        self::assertTrue(self::sized(2048, exponent: "\x01\xFF\xFF\xFF\xFF")->takes());
        foreach (["\x01", "\x02", "\x01\x00\x00", "\x02\x00\x00\x00\x01", "\x01\x00\x00\x00\x00\x01"] as $exponent) {
            self::assertFalse(self::sized(2048, exponent: $exponent)->takes(), bin2hex($exponent));
        }
        self::assertTrue(self::sized(1024)->takesFrom(1024));
        self::assertFalse(self::sized(1023)->takesFrom(1024));
        self::assertFalse(self::sized(2048)->takesFrom(2049));
        self::assertTrue(PublicKey::ed25519(str_repeat("\1", 32))->takes());
        self::assertTrue(PublicKey::ec(Curve::P256, "\x04" . str_repeat("\1", 64))->takesFrom(\PHP_INT_MAX));
    }

}
