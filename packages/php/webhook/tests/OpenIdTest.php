<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use DateTimeImmutable;
use Lunarlight\Bytes\Extension;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\JwkSet;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Webhook\Internal\Token;
use Lunarlight\Webhook\OpenId;
use Lunarlight\Webhook\Proof;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Verified;
use OpenSSLAsymmetricKey;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class OpenIdTest extends TestCase
{
    private const array CLAIMS = [
        'iss' => 'https://issuer.example', 'aud' => 'us', 'email' => 'a@b', 'email_verified' => true,
        'exp' => 1000, 'iat' => 1000,
    ];

    private static OpenSSLAsymmetricKey $key;

    /** @var array{n: string, e: string} */
    private static array $numbers;

    public static function setUpBeforeClass(): void
    {
        $key = openssl_pkey_new(['private_key_bits' => 2048, 'private_key_type' => OPENSSL_KEYTYPE_RSA]);
        self::assertInstanceOf(OpenSSLAsymmetricKey::class, $key);
        $details = openssl_pkey_get_details($key);
        self::assertIsArray($details);
        self::assertIsArray($details['rsa']);
        ['n' => $n, 'e' => $e] = $details['rsa'];
        self::assertIsString($n);
        self::assertIsString($e);
        self::$key = $key;
        self::$numbers = ['n' => $n, 'e' => $e];
    }

    public function testEitherEngineBelievesTheToken(): void
    {
        $verify = static fn(): Verified => self::verify(self::CLAIMS['iat']);
        foreach ([$verify(), Extension::without($verify)] as $verified) {
            self::assertSame(Proof::Presented, $verified->proof);
            self::assertNull($verified->id);
            self::assertNull($verified->until);
        }
        $wrong = static fn(): Verified => self::verify(self::CLAIMS['iat'], ['aud' => 'them'] + self::CLAIMS);
        VerifierTest::assertRefused(Reason::WrongAudience, $wrong);
        VerifierTest::assertRefused(Reason::WrongAudience, static fn(): Verified => Extension::without($wrong));
    }

    /** The engine's issuers and audiences are text. What is none is still held against the token. */
    public function testWhatIsNotTextIsExpectedAllTheSame(): void
    {
        $expected = new OpenId(["\xFF"], 'us', 'a@b');
        VerifierTest::assertRefused(
            Reason::WrongIssuer,
            static fn(): Verified => $expected->verify(
                ['Authorization' => 'Bearer ' . self::token()],
                self::jwks(self::$numbers),
            ),
        );
    }

    public function testATokenIsBelievedForAMinutePastItsTimes(): void
    {
        self::assertSame(Proof::Presented, self::verify(1059)->proof);
        self::assertSame(Proof::Presented, self::verify(940)->proof);
        foreach ([1060, 939] as $now) {
            VerifierTest::assertRefused(Reason::OutsideTolerance, static fn(): Verified => self::verify($now));
        }
    }

    public function testTheTimeIsThisMomentUnlessItIsGiven(): void
    {
        VerifierTest::assertRefused(Reason::OutsideTolerance, static fn(): Verified => self::verify(null));
        $times = ['exp' => time(), 'iat' => time()];
        self::assertSame(Proof::Presented, self::verify(null, $times + self::CLAIMS)->proof);
    }

    public function testAKeyIsWrittenAsOpenSslWritesIt(): void
    {
        $details = openssl_pkey_get_details(self::$key);
        self::assertIsArray($details);
        $written = static fn(string $modulus, string $exponent): string => PublicKey::rsa(
            $modulus,
            $exponent,
        )->toPem();
        self::assertSame($details['key'], $written(self::$numbers['n'], self::$numbers['e']));
        foreach (["\x7F", "\x81", "\x01\xFF\xFF\xFF\xFF"] as $exponent) {
            // A modulus whose first bit is not set, which DER writes with no zero before it.
            $modulus = "\x7F" . str_repeat("\xFF", 256);
            $pem = $written($modulus, $exponent);
            $key = openssl_pkey_get_public($pem);
            self::assertInstanceOf(OpenSSLAsymmetricKey::class, $key);
            $details = openssl_pkey_get_details($key);
            self::assertIsArray($details);
            self::assertSame($pem, $details['key']);
        }
    }

    public function testTheLongestTokenIsRead(): void
    {
        $signed = self::part((string) json_encode(['alg' => 'RS256', 'kid' => '1']))
            . '.' . self::part((string) json_encode(['more' => str_repeat('x', 11_300)]));
        $signature = str_repeat('A', 16 * 1024 - \strlen("{$signed}."));
        $verify = static fn(string $token): Verified => self::expected()
            ->verify(['Authorization' => "Bearer {$token}"], self::jwks(self::$numbers));

        VerifierTest::assertRefused(Reason::WrongSignature, static fn(): Verified => $verify("{$signed}.{$signature}"));
        VerifierTest::assertRefused(
            Reason::Malformed,
            static fn(): Verified => $verify("{$signed}.{$signature}A"),
            'authorization',
        );
    }

    /** @return iterable<string, array{string, string, Reason}> what is sent in place of the numbers */
    public static function numbers(): iterable
    {
        $odd = "\xFF\xFF";
        yield 'the shortest' => [str_repeat("\xFF", 256), "\x03", Reason::WrongSignature];
        yield 'even at its other end' => ["\xFE" . str_repeat("\xFF", 255), "\x03", Reason::WrongSignature];
        yield 'too short' => [str_repeat("\xFF", 255), "\x03", Reason::UnusableKey];
        yield 'too short after its zeros' => ["\0" . str_repeat("\xFF", 255), "\x03", Reason::UnusableKey];
        yield 'the longest' => [str_repeat("\xFF", 1024), "\x03", Reason::WrongSignature];
        yield 'too long' => [str_repeat("\xFF", 1025), "\x03", Reason::UnusableKey];
        yield 'even' => [str_repeat("\xFE", 256), "\x03", Reason::UnusableKey];
        $modulus = str_repeat("\xFF", 256);
        yield 'no exponent' => [$modulus, '', Reason::UnusableKey];
        yield 'an exponent of zero' => [$modulus, "\0", Reason::UnusableKey];
        yield 'an exponent of one' => [$modulus, "\0\x01", Reason::UnusableKey];
        yield 'an even exponent' => [$modulus, "\x02", Reason::UnusableKey];
        yield 'the largest exponent' => [$modulus, "\0\x01{$odd}{$odd}", Reason::WrongSignature];
        yield 'an exponent too large' => [$modulus, "\x02\0\0\0\x01", Reason::UnusableKey];
        yield 'an exponent too long' => [$modulus, "\x01\0\0\0\0\x01", Reason::UnusableKey];
    }

    #[DataProvider('numbers')]
    public function testOnlyAKeyThatIsWorthCheckingWithIsUsed(string $modulus, string $exponent, Reason $reason): void
    {
        VerifierTest::assertRefused(
            $reason,
            static fn(): Verified => self::verify(1000, numbers: ['n' => $modulus, 'e' => $exponent]),
        );
    }

    public function testWhatIsNoTokenIsMalformed(): void
    {
        $head = self::part((string) json_encode(['alg' => 'RS256', 'kid' => '1']));
        $claims = self::part((string) json_encode(self::CLAIMS));
        $long = self::part(str_repeat('x', 1025));
        $longest = self::part(str_repeat('x', 1024));
        $tokens = [
            "Bearer {$head}.{$claims}.{$long}" => Reason::Malformed,
            "bEARER {$head}.{$claims}.{$longest}" => Reason::WrongSignature,
            "Bearer {$head}.{$claims}.AB" => Reason::Malformed,
            "Bearer {$head}.{$claims}.{$longest} " => Reason::Malformed,
            "Bearer {$head}.{$claims}.{$longest}=" => Reason::Malformed,
            "Bearer {$head}.{$claims}" => Reason::Malformed,
            "Bearer {$head}.{$claims}.{$longest}.{$longest}" => Reason::Malformed,
            "Basic {$head}.{$claims}.{$longest}" => Reason::Malformed,
            'Bearer' => Reason::Malformed,
            "Bearer {$head}.{$head}!.{$longest}" => Reason::Malformed,
            "Bearer {$head}!.{$head}.{$longest}" => Reason::Malformed,
            // A header that is no JSON object is no token's.
            'Bearer ' . self::part('7') . ".{$claims}.{$longest}" => Reason::Malformed,
            'Bearer ' . self::part('{') . ".{$claims}.{$longest}" => Reason::Malformed,
            "Bearer {$head}.{$claims}." . str_repeat('A', 16 * 1024 - \strlen("{$head}.{$claims}.") + 1)
                => Reason::Malformed,
        ];
        foreach ($tokens as $token => $reason) {
            VerifierTest::assertRefused(
                $reason,
                static fn(): Verified => self::expected()
                    ->verify(['Authorization' => $token], self::jwks(self::$numbers)),
                $reason === Reason::Malformed ? 'authorization' : null,
            );
        }
    }

    public function testASetThatCannotBeReadIsAKeyThatCannotBeUsed(): void
    {
        foreach (['{"keys":{"a":{}}}', '{"keys":1}', '[]', '{'] as $set) {
            VerifierTest::assertRefused(Reason::UnusableKey, static fn(): JwkSet => OpenId::keys($set));
        }
        $read = OpenId::keys((string) json_encode(['keys' => [['kty' => 'oct', 'k' => 'AQ', 'kid' => 'a']]]));
        self::assertSame('a', $read->only()?->id());
    }

    /** An issuer's name the engine cannot take, as it takes text alone, is matched by the package. */
    public function testAnIssuerThatIsNoTextIsMatchedByThePackage(): void
    {
        $verified = new OpenId(['https://issuer.example', "issuer ÿ"], 'us', 'a@b')->verify(
            ['Authorization' => 'Bearer ' . self::token()],
            self::jwks(self::$numbers),
            new DateTimeImmutable('@1000'),
        );
        self::assertSame(Proof::Presented, $verified->proof);
    }

    /** A shared key signs no token: it could have been made by anyone the key was shared with. */
    public function testASharedKeyChecksNoToken(): void
    {
        $token = Compact::read(self::part('{"alg":"HS256"}') . '.' . self::part('{}') . '.' . self::part('good'));
        $keys = JwkSet::read('{"keys":[{"kty":"oct","k":"AQ"}]}');
        VerifierTest::assertRefused(
            Reason::UnusableKey,
            static fn() => Token::signed($token, $keys, Algorithm::HmacSha256, 'authorization'),
        );
    }

    public function testKeysThatAreNoObjectsAreLeftOut(): void
    {
        $keys = JwkSet::read((string) json_encode(['keys' => ['1', null, ['kid' => 1]]]));
        self::assertSame(3, $keys->skipped());
        VerifierTest::assertRefused(
            Reason::UnknownKey,
            static fn(): Verified => self::expected()->verify(['Authorization' => 'Bearer ' . self::token()], $keys),
        );
    }

    /**
     * @param array<string, mixed> $claims
     * @param ?array{n: string, e: string} $numbers
     */
    private static function verify(?int $now, array $claims = self::CLAIMS, ?array $numbers = null): Verified
    {
        return self::expected()->verify(
            ['Authorization' => 'Bearer ' . self::token($claims)],
            self::jwks($numbers ?? self::$numbers),
            $now === null ? null : new DateTimeImmutable("@{$now}"),
        );
    }

    /** @param array<string, mixed> $claims */
    private static function token(array $claims = self::CLAIMS): string
    {
        $signed = self::part((string) json_encode(['alg' => 'RS256', 'kid' => '1']))
            . '.' . self::part((string) json_encode($claims));
        $signature = '';
        openssl_sign($signed, $signature, self::$key, OPENSSL_ALGO_SHA256);
        self::assertIsString($signature);

        return "{$signed}." . self::part($signature);
    }

    private static function expected(): OpenId
    {
        return new OpenId(['https://issuer.example'], 'us', 'a@b');
    }

    /** @param array{n: string, e: string} $numbers */
    private static function jwks(array $numbers): JwkSet
    {
        $key = ['kid' => '1', 'kty' => 'RSA', 'n' => self::part($numbers['n']), 'e' => self::part($numbers['e'])];

        return JwkSet::read((string) json_encode(['keys' => [['kid' => '0'], $key]]));
    }

    private static function part(string $bytes): string
    {
        return rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=');
    }
}
