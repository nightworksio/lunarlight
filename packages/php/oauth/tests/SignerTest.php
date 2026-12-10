<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Tests;

use Closure;
use DateTimeImmutable;
use InvalidArgumentException;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\KeyError;
use Lunarlight\OAuth\Assertion;
use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\JwkSigner;
use Lunarlight\OAuth\Signer;
use Lunarlight\OAuth\Unsigned;
use Lunarlight\Secret\Secret;
use OpenSSLAsymmetricKey;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use SensitiveParameter;
use Throwable;

final class SignerTest extends TestCase
{
    private const string INPUT = "\x01\x02\x03";

    /**
     * An RSA key whose modulus has 2049 bits, one past whole bytes, made for this test: OpenSSL
     * makes none of that size, as it makes a key of an odd size a bit smaller.
     */
    private const string RSA_2049 = '{"kty":"RSA","n":"AYQom3sWWl7v4QLO1Jn5-64XXmsl3cuhFNpjG2xSfWnXOzYfYwRj_qp9xkoSO3'
        . 'rfk9F2iIJ0MHjcU7-gqQ3DqLXGzVpR_cCS5JL_qKdfiSUGcZOV3HaTb3bzDLXduegOSX50D2KqcxHSSYGcGDVlfQMTWwWNmRAweDSAwh'
        . '_xSbCIoVHKKWDG6BXiLVrFKh3r3lVFSkPrUxT4RfErkQiX5FO7ESOoZwquhy5UoIHkIZYvdvdhcPyaoEoEKjGZ1OGfAYiusBUu9MUqa8'
        . 'qYM4unE4rb8dl8E_FfDfMw_Ub46f0wfQ-sGuI2Vit9y4YyQ0_XwF9h6VUZbte2thxO7RzkeD0","e":"AQAB","d":"EMBhOBEBOhhSI'
        . 'U6PIEyzOZJ_8acts5cHu7EL7ZiAbxaUfe521dQBmUFaUwyxt8jPAVAt7gCuWC5HXagaWPdjtYyXL4RbAM-WFmilfQEDfdnnAZPgctbuu'
        . 'DcfCk4_sq3DKuDpX7xewPB5WaLvQdwCZs_pXWD8r7_XwDRPrGnmYJGN6xJ0cdpcDcWYiUfTSJxzpZcbQl9xLUhrRSTBJXib-5JFRxPJU'
        . '2ZxuYCT5XGXtddkf9AF6rm4VeOLvu147rBMKHr8hA8GMRhlqfoyDNJMcBu-KnLHuXVugcX0ZzXuxrOJC632sivZfVU95DFeBHct2hFqX'
        . '4dSY1b4uOOYiMmPQQ","p":"AaVGySEGIBmr3hzh9aByPWFRaojjmOcuMpkNMeYAl3L-28a1s-8TVWNmk1fZIPASpFCj1_ImLWWNRFpu'
        . 'TPd22UCiOmVSKNwbFnPU-IY1adjed_h9OgBtyABVNCOUKD6-8Cdnw1cluBXNAr8c3aZ2cYPRgJ2kx4opI0WNNAGhMopt","q":"6-ABx'
        . 'TIuEiLIsLh_twIVtbPNpQhXKz1t6yR6eLdJWtZ-XYa_55TkJ-sl9UuM7qViz4GPjdr0euLGe3PmoOEz3GfvRNgf7hzTLu1W5wWmvlUet'
        . 'QGKBKX4gh5abK0VGQIAhBHHLjoyMO9qbybPes0pkHeesuDVBgVvgCPJ5yJSAxE","dp":"3JyFF1Yt2UO3vUhXaP5qRlxsfeMyX15CAQ'
        . 'R37QrCROZSEW12HOzy-mrtHkQGi7I3ekNTAuwbOeMQuIqqo60JeF98VTMBUsKcr2wH-cBe_cMC8I4jobXb1tDHzRn5OWKkQP6FvU1zaX'
        . 'dCyPJE4LeGGpHL2MJB_IgugG3BnljcLsE","dq":"ThYaf-3c0qQxTE_H-A34oe6kZb4dHXN4sB-ja9NBtZDMxKmXXlMsNQrjxhD81wR'
        . 'pcciyfYO-6--nRbdY4mmrgYvm6iOibnGceCyaWGDGkrwbLlEUH_XSD0F9Lf0evuiqww4fom4hr5GS6rkudrj0yZ7QKufDnfqurv0qGhq'
        . 'CjAE","qi":"unQVSowYZgSivBpKRM-jo3LMul1zrqYlCcPxC6HT2EQXpjFMbpZ4t1WVC3ppZpGjp2XqZjhLg7ko3QPbyLPcFfZfw6t2'
        . 'VktTYEMMAu0cNCw4gJikga6KeMXJIWTZMUqa-q2WXyWVYgsbvX4qW16BxvZdSuchxH8fFJhH6fjfb7U"}';

    private static function b64(string $bytes): string
    {
        return rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=');
    }

    private static function unb64(string $text): string
    {
        return (string) base64_decode(strtr($text, '-_', '+/'), true);
    }

    /** @return array<mixed> */
    private static function details(OpenSSLAsymmetricKey $key): array
    {
        $details = openssl_pkey_get_details($key);
        self::assertIsArray($details);

        return $details;
    }

    /** The public half of `key`. */
    private static function public(OpenSSLAsymmetricKey $key): OpenSSLAsymmetricKey
    {
        $pem = self::details($key)['key'];
        self::assertIsString($pem);
        $public = openssl_pkey_get_public($pem);
        self::assertInstanceOf(OpenSSLAsymmetricKey::class, $public);

        return $public;
    }

    /** @return array{array<string, string>, OpenSSLAsymmetricKey} a fresh RSA key of `bits`, as a JWK, and the key */
    private static function rsa(int $bits): array
    {
        $key = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => $bits]);
        self::assertInstanceOf(OpenSSLAsymmetricKey::class, $key);
        $numbers = self::details($key)['rsa'];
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
        ] as $name => $called) {
            self::assertIsString($numbers[$called]);
            $jwk[$name] = self::b64($numbers[$called]);
        }

        return [$jwk, self::public($key)];
    }

    /**
     * @return array{array<string, string>, OpenSSLAsymmetricKey} a fresh key of the curve `crv`, as
     *                                                            a JWK, and the key
     */
    private static function ec(string $crv): array
    {
        [$name, $length] = ['P-256' => ['prime256v1', 32], 'P-384' => ['secp384r1', 48]][$crv];
        $key = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => $name]);
        self::assertInstanceOf(OpenSSLAsymmetricKey::class, $key);
        $numbers = self::details($key)['ec'];
        self::assertIsArray($numbers);
        $jwk = ['kty' => 'EC', 'crv' => $crv];
        foreach (['x', 'y', 'd'] as $member) {
            self::assertIsString($numbers[$member]);
            $jwk[$member] = self::b64(str_pad($numbers[$member], $length, "\0", STR_PAD_LEFT));
        }

        return [$jwk, self::public($key)];
    }

    /**
     * @return array{array<string, string>, non-empty-string} a fresh Ed25519 key, as a JWK, and its
     *                                                        secret key as sodium writes it
     */
    private static function ed25519(): array
    {
        $pair = sodium_crypto_sign_seed_keypair(random_bytes(32));
        $secret = sodium_crypto_sign_secretkey($pair);

        return [[
            'kty' => 'OKP', 'crv' => 'Ed25519',
            'x' => self::b64(sodium_crypto_sign_publickey($pair)),
            'd' => self::b64(substr($secret, 0, 32)),
        ], $secret];
    }

    /** @param array<string, string> $jwk */
    private static function signer(array $jwk): JwkSigner
    {
        return JwkSigner::of(Secret::of(json_encode($jwk, JSON_THROW_ON_ERROR)));
    }

    /**
     * Whether the RSASSA-PSS `signature` of `input` verifies under `key` (RFC 8017, sections 8.1.2
     * and 9.1.2), with a salt as long as the hash.
     *
     * The message has a bit fewer than the modulus: whatever is above them is zero, and so is a
     * whole byte before it where the modulus has one bit past whole bytes.
     */
    private static function pss(OpenSSLAsymmetricKey $key, string $hash, string $input, string $signature): bool
    {
        openssl_public_decrypt($signature, $em, $key, OPENSSL_NO_PADDING);
        self::assertIsString($em);
        $bits = self::details($key)['bits'];
        self::assertIsInt($bits);
        $width = intdiv($bits + 6, 8);
        $before = substr($em, 0, -$width);
        $em = substr($em, -$width);
        $top = 0xFF >> 8 * $width - $bits + 1;
        $length = \strlen(hash($hash, '', true));
        $db = substr($em, 0, -$length - 1);
        $h = substr($em, -$length - 1, $length);
        $mask = '';
        for ($counter = 0; \strlen($mask) < \strlen($db); ++$counter) {
            $mask .= hash($hash, $h . pack('N', $counter), true);
        }
        $db = $db ^ substr($mask, 0, \strlen($db));
        $db[0] = \chr(\ord($db[0]) & $top);
        $salt = substr($db, -$length);

        return trim($before, "\0") === '' && \ord($em[0]) <= $top && $em[-1] === "\xbc"
            && substr($db, 0, -$length) === str_repeat("\0", \strlen($db) - $length - 1) . "\x01"
            && hash_equals($h, hash($hash, str_repeat("\0", 8) . hash($hash, $input, true) . $salt, true));
    }

    /** `raw`, the two numbers of an ECDSA signature side by side, as DER. */
    private static function der(string $raw): string
    {
        $integers = '';
        foreach (str_split($raw, max(1, intdiv(\strlen($raw), 2))) as $number) {
            $number = ltrim($number, "\0");
            $number = \ord($number[0]) >= 0x80 ? "\0{$number}" : $number;
            $integers .= "\x02" . \chr(\strlen($number)) . $number;
        }

        return "\x30" . \chr(\strlen($integers)) . $integers;
    }

    public function testItSignsWithEachAlgorithm(): void
    {
        $secret = 'secret-key-of-thirty-two-bytes!!';
        [$rsa, $rsaKey] = self::rsa(2048);
        [$p256, $p384] = [self::ec('P-256'), self::ec('P-384')];
        [$ed, $edSecret] = self::ed25519();
        // An algorithm JWS does not name signs no token.
        $named = array_filter(Algorithm::cases(), static fn(Algorithm $algorithm): bool => $algorithm->jws() !== null);
        foreach ($named as $algorithm) {
            $kind = substr($algorithm->name(), 0, 2);
            $hash = $algorithm->hash();
            if ($kind === 'HS') {
                $signature = self::signer(['kty' => 'oct', 'k' => self::b64($secret)])->sign($algorithm, self::INPUT);
                self::assertSame(hash_hmac($hash, self::INPUT, $secret, true), $signature);
            } elseif ($kind === 'RS') {
                $signature = self::signer($rsa)->sign($algorithm, self::INPUT);
                self::assertSame(1, openssl_verify(self::INPUT, $signature, $rsaKey, $hash), $algorithm->name());
            } elseif ($kind === 'PS') {
                $signature = self::signer($rsa)->sign($algorithm, self::INPUT);
                self::assertTrue(self::pss($rsaKey, $hash, self::INPUT, $signature), $algorithm->name());
            } elseif ($kind === 'ES') {
                [$jwk, $key] = $algorithm === Algorithm::EcdsaP256Sha256 ? $p256 : $p384;
                $signature = self::signer($jwk)->sign($algorithm, self::INPUT);
                self::assertSame($algorithm === Algorithm::EcdsaP256Sha256 ? 64 : 96, \strlen($signature));
                $verified = openssl_verify(self::INPUT, self::der($signature), $key, $hash);
                self::assertSame(1, $verified, $algorithm->name());
            } else {
                $signature = self::signer($ed)->sign($algorithm, self::INPUT);
                // Ed25519 signs one way alone, so the signature is the one sodium makes with the key.
                self::assertSame(sodium_crypto_sign_detached(self::INPUT, $edSecret), $signature);
            }
        }
    }

    public function testAPssSignatureHasABitFewerThanTheModulusOfAnySize(): void
    {
        $decoded = json_decode(self::RSA_2049, true, flags: JSON_THROW_ON_ERROR);
        self::assertIsArray($decoded);
        [$jwk, $numbers] = [[], []];
        // OpenSSL calls the numbers as the JWK does, but for those of the Chinese remainder theorem.
        $called = ['dp' => 'dmp1', 'dq' => 'dmq1', 'qi' => 'iqmp'];
        foreach ($decoded as $name => $value) {
            self::assertIsString($value);
            $jwk[(string) $name] = $value;
            $numbers[$called[$name] ?? $name] = self::unb64($value);
        }
        unset($numbers['kty']);
        $made = openssl_pkey_new(['rsa' => $numbers]);
        self::assertInstanceOf(OpenSSLAsymmetricKey::class, $made);
        self::assertSame(2049, self::details($made)['bits']);
        $keys = [[$jwk, self::public($made)], self::rsa(2048), self::rsa(2050), self::rsa(2054)];
        self::assertSame(
            [2049, 2048, 2050, 2054],
            array_map(static fn(array $key): mixed => self::details($key[1])['bits'], $keys),
        );
        // A bit of the message's first byte set or cleared that should not be is found once in two
        // signatures, so each key signs 24 times.
        foreach ($keys as [$private, $public]) {
            $signer = self::signer($private);
            for ($run = 0; $run < 24; ++$run) {
                $signature = $signer->sign(Algorithm::RsaPssSha256, (string) $run);
                self::assertTrue(self::pss($public, 'sha256', (string) $run, $signature));
            }
        }
    }

    public function testAnEcdsaSignatureKeepsEachNumberAtTheCurvesLength(): void
    {
        [$jwk, $key] = self::ec('P-256');
        $signer = self::signer($jwk);
        // Each number is below 2^248 once in 256 signatures, and one of 200 runs has one so.
        for ($run = 0; $run < 200; ++$run) {
            $signature = $signer->sign(Algorithm::EcdsaP256Sha256, (string) $run);
            self::assertSame(1, openssl_verify((string) $run, self::der($signature), $key, 'sha256'));
        }
    }

    /** @return iterable<string, array{string, string}> */
    public static function notJwks(): iterable
    {
        foreach ([
            '' => 'json',
            'null' => 'json',
            '[]' => 'json',
            '{}' => 'json',
            '{"kty":1}' => 'json',
            '{"kty":"oct"}' => 'json',
            '{"kty":"oct","k":1}' => 'json',
            '{"kty":"no","k":"a"}' => 'unsupported',
            '{"kty":"oct","k":"!"}' => 'encoding',
            '{"kty":"RSA","n":"AQ","e":"AQAB","d":"AQ"}' => 'invalid',
            '{"kty":"RSA","n":"A","e":"AQAB","d":"AQ"}' => 'encoding',
        ] as $written => $kind) {
            yield "JWK {$written}" => [$written, $kind];
        }
    }

    #[DataProvider('notJwks')]
    public function testItIsMadeOfAJwkThatIsReadAsTheRustCrateReadsIt(string $written, string $kind): void
    {
        try {
            JwkSigner::of(Secret::named('SIGNING_JWK', $written));
            self::fail("{$written} was read");
        } catch (KeyError $error) {
            self::assertSame($kind, $error->kind);
            self::assertSame('SIGNING_JWK', $error->secretName);
        }
    }

    public function testItIsMadeOfAKeyThatSigns(): void
    {
        $public = self::ec('P-256')[0];
        unset($public['d']);
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage('the JWK is a public key, which signs nothing');
        self::signer($public);
    }

    /** @param array<string, string> $jwk */
    private static function unreadable(array $jwk): ?string
    {
        try {
            self::signer($jwk);
        } catch (KeyError $error) {
            return $error->kind;
        }

        return null;
    }

    private static function refusal(Closure $signing): ?string
    {
        try {
            $signing();
        } catch (Unsigned $unsigned) {
            return $unsigned->kind;
        }

        return null;
    }

    public function testItRefusesAKeyOfAnotherKindThanTheAlgorithmTakes(): void
    {
        $oct = self::signer(['kty' => 'oct', 'k' => 'a2V5', 'use' => 'sig']);
        self::assertSame('wrong_key', self::refusal(static fn() => $oct->sign(Algorithm::RsaPkcs1Sha256, self::INPUT)));
        $p256 = self::signer(self::ec('P-256')[0]);
        self::assertSame(
            'wrong_key',
            self::refusal(static fn() => $p256->sign(Algorithm::EcdsaP384Sha384, self::INPUT)),
        );
        self::assertSame('wrong_key', self::refusal(static fn() => $p256->sign(Algorithm::Ed25519, self::INPUT)));
        self::assertSame(
            'no signature of RS256 is made here',
            Unsigned::unsupported(Algorithm::RsaPkcs1Sha256)->getMessage(),
        );
        self::assertSame(Unsigned::UNSUPPORTED, Unsigned::unsupported(Algorithm::RsaPkcs1Sha256)->kind);
    }

    /** @param array<string, string> $jwk */
    private static function refusedWith(array $jwk, Algorithm $algorithm): ?string
    {
        return self::refusal(static fn() => self::signer($jwk)->sign($algorithm, self::INPUT));
    }

    public function testItRefusesAKeyThatIsOfTheKindAndIsNotOneItSignsWith(): void
    {
        self::assertSame('refused', self::refusedWith(self::rsa(1024)[0], Algorithm::RsaPkcs1Sha256));
        self::assertSame('refused', self::refusedWith(self::rsa(4104)[0], Algorithm::RsaPssSha256));
        $one = self::ec('P-256')[0];
        $other = self::ec('P-256')[0];
        self::assertSame(
            'refused',
            self::refusedWith([...$one, 'x' => $other['x'], 'y' => $other['y']], Algorithm::EcdsaP256Sha256),
        );
        self::assertSame(
            'refused',
            self::refusedWith([...$one, 'x' => self::b64(str_repeat("\1", 32))], Algorithm::EcdsaP256Sha256),
        );
        self::assertSame('invalid', self::unreadable([...$one, 'd' => 'AQ']));
        [$ed] = self::ed25519();
        self::assertSame('refused', self::refusedWith([...$ed, 'x' => self::ed25519()[0]['x']], Algorithm::Ed25519));
        self::assertSame('invalid', self::unreadable([...$ed, 'd' => 'AQ']));
    }

    private static function at(string $when): DateTimeImmutable
    {
        return new DateTimeImmutable($when);
    }

    private static function decoded(string $input, int $part): string
    {
        return self::unb64(explode('.', $input)[$part] ?? '');
    }

    public function testAnAssertionIsWrittenInOneOrderWithNoSpace(): void
    {
        $made = Assertion::of('app', 'app', 'https://login.example/token', self::at('2027-01-15T08:00:00.9Z'), 300);
        $input = $made->id('j1')->keyId('k1')->claim(
            'scope',
            "a \"b\"\\\n\x01\u{e9}",
        )->claim('x', "\x08\t\f\r")->signingInput(Algorithm::RsaPkcs1Sha256);
        self::assertSame('{"alg":"RS256","typ":"JWT","kid":"k1"}', self::decoded($input, 0));
        self::assertSame(
            '{"iss":"app","sub":"app","aud":"https://login.example/token","iat":1800000000,"exp":1800000300,'
            . '"jti":"j1","scope":"a \"b\"\\\\\n\u0001' . "\u{e9}" . '","x":"\b\t\f\r"}',
            self::decoded($input, 1),
        );
        self::assertSame('{"alg":"HS256","typ":"JWT"}', self::decoded($made->signingInput(Algorithm::HmacSha256), 0));
    }

    public function testAnAssertionCountsItsSecondsDownBefore1970Too(): void
    {
        $claims = static fn(string $when): string => self::decoded(
            Assertion::of('a', 'b', 'c', self::at($when), 0)->signingInput(Algorithm::HmacSha256),
            1,
        );
        self::assertStringContainsString('"iat":-2,', $claims('1969-12-31T23:59:58.5Z'));
        self::assertStringContainsString('"iat":-1,', $claims('1969-12-31T23:59:59.5Z'));
        self::assertStringContainsString('"iat":-1,', $claims('1969-12-31T23:59:59Z'));
        self::assertStringContainsString('"iat":0,', $claims('1970-01-01T00:00:00.5Z'));
    }

    public function testAnAssertionIsRefusedWhereItCannotBeWritten(): void
    {
        $kind = static function (Assertion $assertion): ?string {
            try {
                $assertion->signingInput(Algorithm::HmacSha256);
            } catch (Failure $failed) {
                return $failed->kind;
            }

            return null;
        };
        $at = self::at('2027-01-15T08:00:00Z');
        $of = static fn(string $issuer, int $lasts, ?DateTimeImmutable $when = null): Assertion
            => Assertion::of($issuer, 'b', 'c', $when ?? $at, $lasts);
        self::assertSame('bad_setting', $kind($of('', 1)));
        self::assertSame('bad_setting', $kind(Assertion::of('a', '', 'c', $at, 1)));
        self::assertSame('bad_setting', $kind(Assertion::of('a', 'b', '', $at, 1)));
        self::assertSame('bad_setting', $kind($of('a', 1)->claim('exp', '1')));
        self::assertSame('bad_setting', $kind($of('a', 1)->claim('x', '1')->claim('x', '2')));
        self::assertSame('bad_setting', $kind($of('a', -1)));
        self::assertSame('bad_setting', $kind($of("\xff", 1)));
        self::assertSame('bad_setting', $kind($of('a', 1)->claim('x', "\xff")));
        self::assertSame('bad_setting', $kind($of('a', 1, self::at('@253402207200'))));
        self::assertNull($kind($of('a', 0, self::at('@253402207200'))));
        self::assertSame('bad_setting', $kind($of('a', 0, self::at('@-377705023202'))));
        self::assertNull($kind($of('a', 1, self::at('@-377705023202'))));
    }

    public function testAnAssertionIsSignedOrNamesWhyItIsNot(): void
    {
        $made = Assertion::of('app', 'app', 'https://login.example/token', self::at('2027-01-15T08:00:00Z'), 300);
        $signed = $made->sign(self::signer(['kty' => 'oct', 'k' => 'a2V5']), Algorithm::HmacSha256);
        self::assertCount(3, explode('.', $signed->expose()));
        self::assertSame('[REDACTED]', (string) $signed);
        $throwing = static fn(Throwable $thrown): Signer => new class ($thrown) implements Signer {
            public function __construct(private readonly Throwable $thrown) {}

            public function sign(Algorithm $algorithm, #[SensitiveParameter] string $input): string
            {
                throw $this->thrown;
            }
        };
        try {
            $made->sign($throwing(Unsigned::wrongKey(Algorithm::HmacSha256)), Algorithm::HmacSha256);
            self::fail('it was signed');
        } catch (Failure $failed) {
            self::assertSame(['unsigned', 'wrong_key'], [$failed->kind, $failed->crypto]);
        }
        try {
            $made->sign(
                $throwing(new RuntimeException('the store at https://user:hunter2@keys.example said no')),
                Algorithm::HmacSha256,
            );
            self::fail('it was signed');
        } catch (Failure $failed) {
            self::assertSame(['unsigned', null], [$failed->kind, $failed->crypto]);
            self::assertSame('the assertion could not be signed', $failed->getMessage());
            self::assertNull($failed->getPrevious());
        }
    }
}
