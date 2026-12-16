<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Exception;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\JwkSet;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\Limits;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\Reason;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use stdClass;
use Throwable;
use TypeError;
use ValueError;

/**
 * What a JWK writes and a set holds, for what the vectors do not ask: the limits a set is read
 * within, as the crate's tables write them, a key's `kid`, `alg` and `use` set anew, a private key
 * published as its public half, a set made, grown and searched, what each shows of itself, and that
 * only the extension makes a set.
 */
final class CryptoJoseTest extends TestCase
{
    /** An Ed25519 seed, which the keys here are made of. */
    private const string SEED = 'a seed of thirty-two bytes, made';

    public function testTheLimitsAreTheCrates(): void
    {
        $limits = Tables::of('crypto')['JWK_LIMITS'];
        $own = new Limits();

        self::assertSame($limits, ['bytes' => Limits::MOST_BYTES, 'keys' => Limits::MOST_KEYS]);
        self::assertSame($limits, ['bytes' => $own->mostBytes(), 'keys' => $own->mostKeys()]);
        $set = $own->bytes(10)->keys(2);
        self::assertSame([10, 2], [$set->mostBytes(), $set->mostKeys()]);
        self::assertSame([Limits::MOST_BYTES, Limits::MOST_KEYS], [$own->mostBytes(), $own->mostKeys()]);
        foreach ([static fn(): Limits => $own->bytes(-1), static fn(): Limits => $own->keys(-1)] as $below) {
            $refused = self::thrown($below);
            self::assertSame([ValueError::class, 'a limit is a count from 0, not -1'], [
                $refused::class,
                $refused->getMessage(),
            ]);
        }
    }

    public function testAJwkIsSaidAnewAndPublishedAsItsPublicHalf(): void
    {
        $private = self::private();
        $public = Jwk::publicOf(self::key()->public()) ?? self::fail('an Ed25519 key has a JWK');
        $named = $public->withId('key-1')->withAlgorithm(Algorithm::Ed25519)->withUsage('sig');

        self::assertSame([null, null, null], [$public->id(), $public->algorithm(), $public->usage()]);
        self::assertSame(['key-1', 'EdDSA', 'sig'], [$named->id(), $named->algorithm(), $named->usage()]);
        self::assertNull($named->withAlgorithm(Algorithm::RsaPkcs1Sha1)->algorithm());
        self::assertSame(self::key()->public()->toJwk(), $public->toPublicJson());
        self::assertSame($public->toPublicJson(), $private->toPublicJson());
        self::assertStringNotContainsString('"d"', $private->toPublicJson() ?? '');
        self::assertSame(
            '{"alg":"EdDSA","crv":"Ed25519","kid":"key-1","kty":"OKP","use":"sig","x":'
                . json_encode(self::x(), JSON_THROW_ON_ERROR) . '}',
            $named->toPublicJson(),
        );
        $shown = $private->withId('key-1')->__debugInfo();
        self::assertSame(['kind' => 'ed25519', 'id' => 'key-1', 'key' => '[REDACTED:JWK]'], $shown);
        self::assertNull(self::shared()->toPublicJson());
        $mlDsa = PublicKey::mlDsa(KeyKind::MlDsa44, str_repeat("\1", PublicKey::ML_DSA_44_LENGTH));
        self::assertNull(Jwk::publicOf($mlDsa));
    }

    public function testASetIsMadeGrownAndSearched(): void
    {
        $one = (Jwk::publicOf(self::key()->public()) ?? self::fail('an Ed25519 key has a JWK'))->withId('one');
        $set = JwkSet::of([$one, self::shared(), self::private()->withId('two')]);
        $grown = $set->with($one->withId('three'));

        self::assertSame(['one', null, 'two'], array_map(static fn(Jwk $key): ?string => $key->id(), $set->keys()));
        self::assertSame('three', ($grown->find('three') ?? self::fail('three is in the set'))->id());
        self::assertNull($set->find('three'));
        self::assertNull($set->only());
        self::assertSame('one', (JwkSet::of([$one])->only() ?? self::fail('one key is the only one'))->id());
        $public = $one->toPublicJson() ?? self::fail('an Ed25519 key is published');
        $two = self::private()->withId('two')->toPublicJson() ?? self::fail('a private key is published');
        self::assertSame("{\"keys\":[{$public},{$two}]}", $set->toJson());
        self::assertSame(['keys' => 3, 'skipped' => 0], $set->__debugInfo());

        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $refused = self::thrown(static fn(): JwkSet => JwkSet::of([$one, new stdClass()]));
        self::assertSame([TypeError::class, 'a key is a Lunarlight\Crypto\Jwk'], [
            $refused::class,
            $refused->getMessage(),
        ]);
    }

    public function testASetIsReadWithinItsLimitsAndPassesOverWhatItDoesNotRead(): void
    {
        $member = self::private()->withId('one')->toPublicJson() ?? self::fail('a private key is published');
        $written = "{\"keys\":[{$member},{\"kty\":\"none\",\"kid\":\"new\"},7]}";
        $set = JwkSet::read($written);

        self::assertCount(1, $set->keys());
        self::assertSame([2, true, false], [$set->skipped(), $set->skips('new'), $set->skips('one')]);
        self::assertSame(['keys' => 1, 'skipped' => 2], $set->__debugInfo());
        self::assertCount(1, JwkSet::read($written, new Limits()->keys(3))->keys());
        foreach ([new Limits()->keys(2), new Limits()->bytes(\strlen($written) - 1)] as $limits) {
            $refused = self::thrown(static fn(): JwkSet => JwkSet::read($written, $limits));
            self::assertInstanceOf(KeyError::class, $refused);
            self::assertSame(Reason::TooLarge, $refused->reason);
        }
    }

    public function testNoSetIsWrittenOrSerialisedOrMadeElsewhere(): void
    {
        $set = JwkSet::of([self::private()]);
        $class = new ReflectionClass($set);
        self::assertTrue($class->isFinal());
        self::assertFalse($class->hasMethod('__toString'));
        try {
            serialize($set);
            self::fail('a set was serialised');
        } catch (Exception $refused) {
            self::assertSame('Serialization of \'' . JwkSet::class . '\' is not allowed', $refused->getMessage());
        }
        $scope = self::class;
        self::assertSame("Call to private Lunarlight\\Crypto\\JwkSet::__construct() from scope {$scope}", self::made(
            JwkSet::class,
        ));
        $refused = self::thrown(static fn(): mixed => new ReflectionMethod(JwkSet::class, '__construct')->invoke($set));
        self::assertSame(
            [Error::class, 'the object is not made: only the extension makes one'],
            [$refused::class, $refused->getMessage()],
        );
    }

    /** The Ed25519 key of {@see self::SEED}. */
    private static function key(): PrivateKey
    {
        return PrivateKey::ed25519(new Secret(self::SEED));
    }

    /** The JWK of {@see self::key()} with its private member. */
    private static function private(): Jwk
    {
        $public = json_decode(self::key()->public()->toJwk() ?? '', true, flags: JSON_THROW_ON_ERROR);
        \assert(\is_array($public));
        $d = rtrim(strtr(base64_encode(self::SEED), '+/', '-_'), '=');

        return Jwk::readSecret(new Secret(json_encode([...$public, 'd' => $d], JSON_THROW_ON_ERROR), 'JWK'));
    }

    /** The `x` of {@see self::key()}'s JWK. */
    private static function x(): string
    {
        $public = json_decode(self::key()->public()->toJwk() ?? '', true, flags: JSON_THROW_ON_ERROR);
        \assert(\is_array($public) && \is_string($public['x']));

        return $public['x'];
    }

    /** A shared key's JWK, which no set publishes. */
    private static function shared(): Jwk
    {
        return Jwk::readSecret(new Secret('{"kty":"oct","k":"c2VjcmV0"}', 'JWK'));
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
