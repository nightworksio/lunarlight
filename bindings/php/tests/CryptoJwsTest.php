<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Exception;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Claims;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\JwkSet;
use Lunarlight\Crypto\Jws;
use Lunarlight\Crypto\JwsError;
use Lunarlight\Crypto\JwsReason;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use Throwable;
use TypeError;
use ValueError;

/**
 * What a token signs and how it is read and checked, for what the vectors do not ask: a token
 * signed by each kind of key the signer takes and read back, the bound it is read within, the
 * refusals of what is handed of another type, a JWT's claims and what they show, each refusal
 * explained as the crate explains it, and that only the extension makes a token or a refusal.
 */
final class CryptoJwsTest extends TestCase
{
    /** An Ed25519 seed, which the tests sign with. */
    private const string SEED = 'a seed of thirty-two bytes, made';

    /** What a token signs here. */
    private const string PAYLOAD = '{"iss":"joe"}';

    public function testATokenSignedIsReadAndCheckedByItsKey(): void
    {
        $header = Jws::jwtHeader(Algorithm::Ed25519, 'one') ?? self::fail('EdDSA has a JWS name');
        $signed = Jws::sign(Algorithm::Ed25519, self::key(), $header, self::PAYLOAD);
        $token = Compact::read($signed->expose());
        $keys = JwkSet::of([self::public()->withId('one')]);
        $algorithm = $token->algorithm([Algorithm::HmacSha256, Algorithm::Ed25519]);
        $key = $token->key($keys, $algorithm);
        $token->verify($algorithm, $key);

        self::assertNull($signed->name);
        self::assertSame(Algorithm::Ed25519, $algorithm);
        self::assertSame(['EdDSA', 'JWT', 'one', null], [
            $token->member('alg'),
            $token->member('typ'),
            $token->keyId(),
            $token->member('none'),
        ]);
        self::assertSame(Jws::signingInput($header, self::PAYLOAD), $token->signingInput());
        self::assertSame($signed->expose(), Jws::compact($token->signingInput(), $token->signature())->expose());
        self::assertSame([self::PAYLOAD, 64], [$token->payload(), \strlen($token->signature())]);
        self::assertSame(['alg' => 'EdDSA', 'kid' => 'one'], $token->__debugInfo());

        $other = Compact::read(Jws::compact($token->signingInput(), str_repeat("\1", 64))->expose());
        self::assertSame(JwsReason::WrongSignature, self::refusal(static fn() => $other->verify($algorithm, $key)));
        $long = Compact::read(
            Jws::compact($token->signingInput(), str_repeat("\1", Jws::MOST_SIGNATURE_BYTES + 1))->expose(),
        );
        self::assertSame(JwsReason::Malformed, self::refusal(static fn() => $long->verify($algorithm, $key)));
        $shared = Jwk::readSecret(new Secret('{"kty":"oct","k":"c2VjcmV0"}'));
        self::assertSame(JwsReason::UnfitKey, self::refusal(static fn() => $token->verify($algorithm, $shared)));
    }

    public function testATokenIsSignedByEachKeyTheSignerTakes(): void
    {
        $header = Jws::jwtHeader(Algorithm::HmacSha256) ?? self::fail('HS256 has a JWS name');
        $secret = new Secret('a secret of a webhook', 'TOKEN_KEY');
        $signed = [
            Jws::sign(Algorithm::HmacSha256, new SharedKey('a secret of a webhook'), $header, self::PAYLOAD),
            Jws::sign(Algorithm::HmacSha256, $secret, $header, self::PAYLOAD),
        ];

        self::assertSame($signed[0]->expose(), $signed[1]->expose());
        self::assertSame('{"alg":"HS256","typ":"JWT"}', $header);
        self::assertNull(Jws::jwtHeader(Algorithm::RsaPkcs1Sha1));
        self::assertSame(
            '{"alg":"HS256","typ":"invite+jwt","kid":"k1"}',
            Jws::jwtHeader(Algorithm::HmacSha256, 'k1', 'invite+jwt'),
        );
        self::assertInstanceOf(
            CryptoError::class,
            self::thrown(static fn(): Secret => Jws::sign(Algorithm::Ed25519, new SharedKey('k'), $header, '')),
        );
        self::assertInstanceOf(
            TypeError::class,
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            self::thrown(static fn(): Secret => Jws::sign(Algorithm::HmacSha256, 'whsec', $header, '')),
        );
    }

    public function testATokenIsReadWithinItsBound(): void
    {
        $token = Jws::compact(Jws::signingInput('{"alg":"HS256"}', ''), 'signature')->expose();
        $long = str_pad($token, Jws::MOST_COMPACT_BYTES + 1, 'A', STR_PAD_LEFT);

        self::assertSame('', Compact::read($token, \strlen($token))->payload());
        $shorter = \strlen($token) - 1;
        self::assertSame(JwsReason::Malformed, self::refusal(static fn() => Compact::read($token, $shorter)));
        self::assertSame(JwsReason::Malformed, self::refusal(static fn() => Compact::read($long)));
        $refused = self::thrown(static fn(): Compact => Compact::read($token, -1));
        self::assertSame([ValueError::class, 'most is a count from 0, not -1'], [
            $refused::class,
            $refused->getMessage(),
        ]);
        $mistyped = self::thrown(
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): Algorithm => Compact::read($token)->algorithm([Algorithm::HmacSha256, 'HS256']),
        );
        self::assertSame([TypeError::class, 'an algorithm is a Lunarlight\Crypto\Algorithm'], [
            $mistyped::class,
            $mistyped->getMessage(),
        ]);
    }

    public function testClaimsAreWrittenInTheirOrderAndShowTheirNamesAlone(): void
    {
        $claims = new Claims()->text('sub', 'a person')->number('exp', 1_700_000_000);

        self::assertSame('{"sub":"a person","exp":1700000000}', $claims->written()?->expose());
        self::assertSame('{}', new Claims()->written()?->expose());
        self::assertNull($claims->text('sub', 'another')->written());
        self::assertSame(['names' => ['sub', 'exp']], $claims->__debugInfo());
        self::assertStringNotContainsString('a person', print_r($claims, true));
    }

    public function testTheClaimsATokenMakesAreReadInTheirOrderAsJsonDecodeReadsThem(): void
    {
        $claims = '{"sub":"joe","0":[1,{"a":null}],"exp":1.5}';
        $signed = Compact::read(Jws::compact(Jws::signingInput('{"alg":"HS256"}', $claims), 'signature')->expose());
        $unsigned = Compact::read(Jws::compact(Jws::signingInput('{"alg":"HS256"}', $claims), '')->expose());

        self::assertSame(json_decode($claims, true), $signed->unverifiedClaims());
        self::assertSame(['sub', 0, 'exp'], array_keys($signed->unverifiedClaims()));
        self::assertSame(JwsReason::Malformed, self::refusal(static fn() => $unsigned->unverifiedClaims()));
        $repeated = Jws::signingInput('{"alg":"HS256"}', '{"a":{"b":1,"b":2}}');
        $twice = Compact::read(Jws::compact($repeated, 'signature')->expose());
        self::assertSame(JwsReason::Malformed, self::refusal(static fn() => $twice->unverifiedClaims()));
    }

    public function testARefusalSaysWhyAndExplainsItselfAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0034', 401, 'Unsigned', 'Sign it again.', 'https://acme.example/errors');
        $refused = self::thrown(static fn(): Compact => Compact::read('two.parts'));
        self::assertInstanceOf(JwsError::class, $refused);

        self::assertSame([JwsReason::Malformed, JwsReason::Malformed, 'malformed'], [
            $refused->reason,
            $refused->reason(),
            $refused->kind(),
        ]);
        self::assertSame('the token is not a JWS in its compact form', $refused->getMessage());
        self::assertSame([$code->code, $refused->getMessage()], [
            $refused->explain($code)->code->code,
            $refused->explain($code)->detail(),
        ]);
    }

    public function testNoTokenOrClaimsAreWrittenOrSerialisedAndOnlyTheExtensionMakesOne(): void
    {
        $token = Compact::read(Jws::compact(Jws::signingInput('{"alg":"HS256"}', ''), 'signature')->expose());
        foreach ([$token, new Claims()] as $held) {
            $class = new ReflectionClass($held);
            self::assertTrue($class->isFinal(), $held::class);
            self::assertFalse($class->hasMethod('__toString'), $held::class);
            try {
                serialize($held);
                self::fail($held::class . ' was serialised');
            } catch (Exception $refused) {
                self::assertSame('Serialization of \'' . $held::class . '\' is not allowed', $refused->getMessage());
            }
        }
        $scope = self::class;
        $made = [
            Compact::class => $token,
            Jws::class => null,
            JwsError::class => self::thrown(static fn(): Compact => Compact::read('')),
        ];
        foreach ($made as $class => $object) {
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
            if ($object !== null) {
                $constructor = new ReflectionMethod($class, '__construct');
                $refused = self::thrown(static fn(): mixed => $constructor->invoke($object));
                self::assertSame(
                    [Error::class, 'the object is not made: only the extension makes one'],
                    [$refused::class, $refused->getMessage()],
                    $class,
                );
            }
        }
    }

    /** The Ed25519 key of {@see self::SEED}. */
    private static function key(): PrivateKey
    {
        return PrivateKey::ed25519(new Secret(self::SEED));
    }

    /** The JWK of {@see self::key()}'s public half. */
    private static function public(): Jwk
    {
        return Jwk::publicOf(self::key()->public()) ?? self::fail('an Ed25519 key has a JWK');
    }

    /** @param Closure(): mixed $call */
    private static function refusal(Closure $call): JwsReason
    {
        $refused = self::thrown($call);
        self::assertInstanceOf(JwsError::class, $refused);
        self::assertSame($refused->reason, $refused->reason());

        return $refused->reason;
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        try {
            new $class();
        } catch (Error $refused) {
            return $refused->getMessage();
        }

        return 'made';
    }

    /** @param Closure(): mixed $call */
    private static function thrown(Closure $call): Throwable
    {
        try {
            $call();
        } catch (Throwable $thrown) {
            return $thrown;
        }

        throw new RuntimeException('it was not refused');
    }
}
