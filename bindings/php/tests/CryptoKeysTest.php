<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Error;
use Exception;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\CoseKey;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Curve;
use Lunarlight\Crypto\DrawError;
use Lunarlight\Crypto\DrawReason;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\Key;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\Pem;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\Reason;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Crypto\Signer;
use Lunarlight\Crypto\Verifier;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;
use Random\Randomizer;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use stdClass;
use Throwable;
use TypeError;

/**
 * What a key signs and checks, for what the vectors do not ask: every algorithm's names and the kind
 * of key it takes, each kind's curve, the bounds of a key as the crate's tables write them, the keys
 * made of their numbers, a JWK's members, the refusals of what signs with no key or the wrong one,
 * what is drawn where the caller hands no randomizer or one that throws, an RSA key of every size
 * that is drawn, what each shows of itself, and that only the extension makes a key or a refusal.
 */
final class CryptoKeysTest extends TestCase
{
    /** An Ed25519 seed, which the tests sign with. */
    private const string SEED = 'a seed of thirty-two bytes, made';

    /** What a key signs here. */
    private const string MESSAGE = 'a message every key here signs';

    public function testEachAlgorithmIsNamedAsTheCrateNamesIt(): void
    {
        $named = [];
        foreach (Algorithm::cases() as $algorithm) {
            $named[$algorithm->value] = [
                $algorithm->key()->value,
                $algorithm->signs(),
                $algorithm->jws(),
                $algorithm->http(),
                $algorithm->cose(),
            ];
            self::assertTrue($algorithm->fits($algorithm->key()), $algorithm->value);
            self::assertSame($algorithm, Algorithm::fromCose($algorithm->cose() ?? 0) ?? $algorithm);
        }

        self::assertSame([
            'HmacSha256' => ['shared', true, 'HS256', 'hmac-sha256', 5],
            'HmacSha384' => ['shared', true, 'HS384', null, 6],
            'HmacSha512' => ['shared', true, 'HS512', null, 7],
            'RsaPkcs1Sha256' => ['rsa', true, 'RS256', 'rsa-v1_5-sha256', -257],
            'RsaPkcs1Sha384' => ['rsa', true, 'RS384', null, -258],
            'RsaPkcs1Sha512' => ['rsa', true, 'RS512', null, -259],
            'RsaPkcs1Sha1' => ['rsa', false, null, null, -65535],
            'RsaPssSha256' => ['rsa', true, 'PS256', null, -37],
            'RsaPssSha384' => ['rsa', true, 'PS384', null, -38],
            'RsaPssSha512' => ['rsa', true, 'PS512', 'rsa-pss-sha512', -39],
            'EcdsaP256Sha256' => ['ec_p256', true, 'ES256', 'ecdsa-p256-sha256', -7],
            'EcdsaP256Sha384' => ['ec_p256', true, null, null, null],
            'EcdsaP384Sha256' => ['ec_p384', true, null, null, null],
            'EcdsaP384Sha384' => ['ec_p384', true, 'ES384', 'ecdsa-p384-sha384', -35],
            'Ed25519' => ['ed25519', true, 'EdDSA', 'ed25519', -8],
            'MlDsa44' => ['ml_dsa_44', false, null, null, -48],
            'MlDsa65' => ['ml_dsa_65', false, null, null, -49],
            'MlDsa87' => ['ml_dsa_87', false, null, null, -50],
        ], $named);
        self::assertFalse(Algorithm::EcdsaP256Sha256->fits(KeyKind::EcP384));
        self::assertSame(
            [Algorithm::Ed25519, null, null, null],
            [
                Algorithm::fromJws('Ed25519'),
                Algorithm::fromJws('es256'),
                Algorithm::fromHttp('HS256'),
                Algorithm::fromCose(0),
            ],
        );
    }

    public function testEachKindIsOnItsCurve(): void
    {
        $curves = array_map(static fn(KeyKind $kind): ?Curve => $kind->curve(), KeyKind::cases());

        self::assertSame([null, null, Curve::P256, Curve::P384, null, null, null, null], $curves);
        self::assertSame([32, 48], [Curve::P256->length(), Curve::P384->length()]);
        self::assertSame([KeyKind::EcP256, KeyKind::EcP384], [Curve::P256->kind(), Curve::P384->kind()]);
    }

    public function testAMethodOfACaseTakesTheArgumentsItNames(): void
    {
        $calls = [
            [Algorithm::Ed25519, 'key', 0],
            [Algorithm::Ed25519, 'signs', 0],
            [Algorithm::Ed25519, 'jws', 0],
            [Algorithm::Ed25519, 'http', 0],
            [Algorithm::Ed25519, 'cose', 0],
            [Algorithm::Ed25519, 'fits', 1],
            [Algorithm::Ed25519, 'fromJws', 1],
            [Algorithm::Ed25519, 'fromHttp', 1],
            [Algorithm::Ed25519, 'fromCose', 1],
            [KeyKind::Rsa, 'curve', 0],
            [Curve::P256, 'length', 0],
            [Curve::P256, 'kind', 0],
            [Curve::P256, 'signatureFromDer', 1],
            [Curve::P256, 'signatureToDer', 1],
        ];
        foreach ($calls as [$case, $name, $count]) {
            $method = $case::class . "::{$name}()";
            $given = $count === 0 ? [1] : [];
            try {
                // Called as reflection calls it, which hands the arguments on as any call does.
                new ReflectionMethod($case, $name)->invoke($case, ...$given);
                self::fail("{$method} took what it was given");
            } catch (ArgumentCountError $refused) {
                $said = $count === 0 ? 'exactly 0 arguments, 1 given' : 'exactly 1 argument, 0 given';
                self::assertSame("{$method} expects {$said}", $refused->getMessage());
            }
        }
    }

    public function testTheBoundsAreTheCrates(): void
    {
        $lengths = Tables::of('crypto')['ML_DSA_LENGTHS'];
        $drawn = Tables::of('crypto-rustcrypto')['DRAWN'];
        \assert(\is_array($lengths) && \is_array($drawn));

        self::assertSame(
            [$lengths['ml_dsa_44'], $lengths['ml_dsa_65'], $lengths['ml_dsa_87']],
            [PublicKey::ML_DSA_44_LENGTH, PublicKey::ML_DSA_65_LENGTH, PublicKey::ML_DSA_87_LENGTH],
        );
        // Read as PHP reads a constant it is named, so that what the stub declares is not taken as
        // the answer.
        $constants = array_map(
            static fn(string $name): mixed => \constant($name),
            [
                PublicKey::class . '::ED25519_LENGTH',
                PrivateKey::class . '::ED25519_SEED_LENGTH',
                PublicKey::class . '::MOST_RSA_BYTES',
                PublicKey::class . '::FEWEST_RSA_BITS',
                PublicKey::class . '::MOST_RSA_BITS',
                PublicKey::class . '::MOST_KEY_BYTES',
                PublicKey::class . '::MOST_TEXT_BYTES',
            ],
        );
        self::assertSame([32, 32, 2048, 2048, 8192, 32768, 65536], $constants);
        self::assertSame([2048, 3072, 4096, 8192], $drawn['rsa_bits']);
        foreach ([1024, 2047, 6144, 16384, 0, -2048] as $bits) {
            $refused = self::thrown(static fn(): PrivateKey => PrivateKey::drawnRsa($bits));
            self::assertInstanceOf(DrawError::class, $refused);
            self::assertSame(DrawReason::UnsupportedBits, $refused->reason, (string) $bits);
        }
    }

    public function testAPublicKeyIsMadeOfItsNumbersAndTakenByItsSize(): void
    {
        $private = self::ed25519();
        $public = $private->public();
        $point = PrivateKey::drawn(KeyKind::EcP256)->public();
        $rsa = PrivateKey::drawnRsa(2048)->public();
        $pkcs1 = $rsa->toPkcs1() ?? self::fail('an RSA key has PKCS#1');
        $jwk = json_decode($rsa->toJwk() ?? '', true, flags: JSON_THROW_ON_ERROR);
        \assert(\is_array($jwk) && \is_string($jwk['n']) && \is_string($jwk['e']));
        $ec = json_decode($point->toJwk() ?? '', true, flags: JSON_THROW_ON_ERROR);
        \assert(\is_array($ec) && \is_string($ec['x']) && \is_string($ec['y']));

        self::assertTrue(PublicKey::ed25519(substr($public->toSpki(), -32))->equals($public));
        self::assertTrue(PublicKey::rsa(self::unbased($jwk['n']), self::unbased($jwk['e']))->equals($rsa));
        self::assertTrue(PublicKey::raw(KeyKind::Rsa, $pkcs1)->equals($rsa));
        self::assertTrue(
            PublicKey::ec(Curve::P256, "\4" . self::unbased($ec['x']) . self::unbased($ec['y']))->equals($point),
        );
        self::assertFalse($public->equals($point));
        self::assertSame([null, null], [$public->toPkcs1(), $point->toPkcs1()]);
        self::assertSame(Pem::armour('PUBLIC KEY', $rsa->toSpki()), $rsa->toPem());
        self::assertSame([true, true, false], [$rsa->takesFrom(-1), $rsa->takesFrom(2048), $rsa->takesFrom(3072)]);
        self::assertSame([KeyKind::Rsa, 2048], [$rsa->kind(), $rsa->bits()]);
        self::assertSame(['kind' => 'ed25519', 'bits' => 256], $public->__debugInfo());
        self::assertSame(
            Reason::Unsupported,
            self::refusal(static fn(): PublicKey => PublicKey::mlDsa(KeyKind::Rsa, str_repeat("\0", 1312))),
        );
        $mlDsa = PublicKey::mlDsa(KeyKind::MlDsa44, str_repeat("\1", PublicKey::ML_DSA_44_LENGTH));
        self::assertSame([KeyKind::MlDsa44, null], [$mlDsa->kind(), $mlDsa->toJwk()]);
    }

    public function testACoseKeyIsReadWithItsAlgorithmAndTheBytesItTook(): void
    {
        $read = PublicKey::fromCose(self::cose() . "\xFF\xFF");
        $spki = 'MCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=';

        self::assertSame([Algorithm::Ed25519, 42], [$read->algorithm(), $read->length()]);
        self::assertTrue($read->key()->equals(PublicKey::fromSpki(self::unbased(strtr($spki, '+/', '-_')))));
        self::assertSame(Reason::Encoding, self::refusal(static fn(): mixed => PublicKey::fromCose('')));
    }

    public function testAPrivateKeyIsMadeOfItsNumbersAndShowsNoneOfThem(): void
    {
        $seed = new Secret(self::SEED, 'SIGNING_KEY');
        $key = PrivateKey::ed25519($seed);
        $drawn = PrivateKey::drawn(KeyKind::EcP384);
        $point = $drawn->public();
        $ec = json_decode($drawn->public()->toJwk() ?? '', true, flags: JSON_THROW_ON_ERROR);
        \assert(\is_array($ec) && \is_string($ec['x']) && \is_string($ec['y']));
        $scalar = substr($drawn->exposePkcs8(), 35, 48);
        $written = "\4" . self::unbased($ec['x']) . self::unbased($ec['y']);
        $made = PrivateKey::ec(Curve::P384, new Secret($scalar, 'EC_KEY'), $written);

        self::assertSame(
            ['SIGNING_KEY', '[REDACTED:SIGNING_KEY]', KeyKind::Ed25519, null],
            [$key->name, $key->redacted(), $key->kind(), $key->carried()],
        );
        self::assertSame(
            ['kind' => 'ed25519', 'name' => 'SIGNING_KEY', 'key' => '[REDACTED:SIGNING_KEY]'],
            $key->__debugInfo(),
        );
        self::assertStringStartsWith("-----BEGIN PRIVATE KEY-----\n", $key->exposePem());
        self::assertSame($key->exposePkcs8(), PrivateKey::fromPem(new Secret($key->exposePem()))->exposePkcs8());
        self::assertTrue($made->public()->equals($point));
        self::assertTrue(($made->carried() ?? self::fail('an EC key carries its point'))->equals($point));
        self::assertSame('EC_KEY', $made->name);

        $other = PrivateKey::drawn(KeyKind::EcP384)->public()->toSpki();
        $unpaired = PrivateKey::ec(Curve::P384, new Secret($scalar, 'EC_KEY'), substr($other, -97));
        $refused = self::thrown(static fn(): PublicKey => $unpaired->public());
        self::assertInstanceOf(CryptoError::class, $refused);
        self::assertSame([Failure::Refused, 'EC_KEY'], [$refused->failure, $refused->name]);
    }

    public function testAKeyIsReadForTheAlgorithmItSignsUnder(): void
    {
        $shared = Key::read(Algorithm::HmacSha256, new Secret('whsec', 'WEBHOOK'));
        $private = Key::read(Algorithm::Ed25519, new Secret(self::ed25519()->exposePem(), 'SIGNING_KEY'));

        self::assertInstanceOf(SharedKey::class, $shared);
        self::assertInstanceOf(PrivateKey::class, $private);
        self::assertSame(['WEBHOOK', 'SIGNING_KEY'], [$shared->name, $private->name]);
    }

    public function testAJwkSaysWhatItIsFor(): void
    {
        $key = self::ed25519();
        $public = json_decode($key->public()->toJwk() ?? '', true, flags: JSON_THROW_ON_ERROR);
        \assert(\is_array($public));
        $written = json_encode(['kid' => 'key-1', 'alg' => 'EdDSA', 'use' => 'sig', ...$public], JSON_THROW_ON_ERROR);
        $jwk = Jwk::read($written);
        $shared = Jwk::readSecret(new Secret('{"kty":"oct","k":"c2VjcmV0","use":"enc"}', 'JWK'));

        self::assertSame(
            ['key-1', 'EdDSA', 'sig', KeyKind::Ed25519, null, null, null],
            [
                $jwk->id(),
                $jwk->algorithm(),
                $jwk->usage(),
                $jwk->kind(),
                $jwk->private(),
                $jwk->shared(),
                $jwk->signing(),
            ],
        );
        self::assertTrue(($jwk->public() ?? self::fail('a JWK of OKP is public'))->equals($key->public()));
        self::assertInstanceOf(PublicKey::class, $jwk->verifying());
        self::assertSame([true, false], [$jwk->fits(Algorithm::Ed25519), $jwk->fits(Algorithm::EcdsaP256Sha256)]);
        self::assertSame(['kind' => 'ed25519', 'id' => 'key-1', 'key' => null], $jwk->__debugInfo());

        self::assertSame([KeyKind::Shared, null, null], [$shared->kind(), $shared->id(), $shared->public()]);
        self::assertInstanceOf(SharedKey::class, $shared->shared());
        self::assertInstanceOf(SharedKey::class, $shared->signing());
        self::assertInstanceOf(SharedKey::class, $shared->verifying());
        self::assertFalse($shared->fits(Algorithm::HmacSha256));
        self::assertSame(['kind' => 'shared', 'id' => null, 'key' => '[REDACTED:JWK]'], $shared->__debugInfo());
    }

    public function testAPrivateJwkSignsWhatItsPublicHalfChecks(): void
    {
        $key = self::ed25519();
        $public = json_decode($key->public()->toJwk() ?? '', true, flags: JSON_THROW_ON_ERROR);
        \assert(\is_array($public));
        $d = rtrim(strtr(base64_encode(self::SEED), '+/', '-_'), '=');
        $jwk = Jwk::readSecret(new Secret(json_encode([...$public, 'd' => $d], JSON_THROW_ON_ERROR), 'JWK'));
        $signing = $jwk->signing();
        self::assertInstanceOf(PrivateKey::class, $signing);
        $signature = Signer::sign(Algorithm::Ed25519, $signing, self::MESSAGE);

        self::assertSame(Signer::sign(Algorithm::Ed25519, $key, self::MESSAGE), $signature);
        self::assertTrue(Verifier::verify(Algorithm::Ed25519, $jwk->verifying(), self::MESSAGE, $signature));
        self::assertSame(['kind' => 'ed25519', 'id' => null, 'key' => '[REDACTED:JWK]'], $jwk->__debugInfo());
        self::assertSame('JWK', ($jwk->private() ?? self::fail('a JWK with d is private'))->name);
    }

    public function testASecretIsReadAndSignedWithInTheOneStep(): void
    {
        $tag = Signer::sign(Algorithm::HmacSha256, new Secret('whsec', 'WEBHOOK'), self::MESSAGE);
        $key = new SharedKey('whsec');

        self::assertSame($key->hmac(\Lunarlight\Crypto\Hash::Sha256, self::MESSAGE), $tag);
        self::assertTrue(Verifier::verify(Algorithm::HmacSha256, $key, self::MESSAGE, $tag));
        self::assertSame($tag, Signer::sign(Algorithm::HmacSha256, $key, self::MESSAGE));
        $signed = Signer::sign(Algorithm::Ed25519, new Secret(self::ed25519()->exposePem()), self::MESSAGE);
        self::assertSame(Signer::sign(Algorithm::Ed25519, self::ed25519(), self::MESSAGE), $signed);
    }

    /** @return iterable<string, array{Closure(): mixed, Failure, ?string}> */
    public static function failures(): iterable
    {
        $named = static fn(): PrivateKey => PrivateKey::ed25519(new Secret(self::SEED, 'SIGNING_KEY'));
        yield 'a key of the wrong kind' => [
            static fn(): string => Signer::sign(Algorithm::EcdsaP256Sha256, $named(), self::MESSAGE),
            Failure::WrongKey,
            'SIGNING_KEY',
        ];
        yield 'a check with a key of the wrong kind' => [
            static fn(): bool => Verifier::verify(Algorithm::HmacSha256, $named()->public(), self::MESSAGE, ''),
            Failure::WrongKey,
            null,
        ];
        yield 'an algorithm that is checked and never made' => [
            static fn(): string => Signer::sign(Algorithm::RsaPkcs1Sha1, PrivateKey::drawnRsa(2048), self::MESSAGE),
            Failure::Unsupported,
            null,
        ];
        yield 'a secret that holds no key' => [
            static fn(): string => Signer::sign(Algorithm::Ed25519, new Secret('no key', 'SIGNING_KEY'), self::MESSAGE),
            Failure::Unread,
            'SIGNING_KEY',
        ];
    }

    /** @param Closure(): mixed $call */
    #[DataProvider('failures')]
    public function testWhatCannotBeDoneWithAKeySaysWhy(Closure $call, Failure $failure, ?string $name): void
    {
        $refused = self::thrown($call);
        self::assertInstanceOf(CryptoError::class, $refused);

        self::assertSame([$failure, $failure->value, $name], [$refused->failure, $refused->kind(), $refused->name]);
    }

    public function testAKeyThatCannotBeReadIsUnreadAsTheCrateExplainsIt(): void
    {
        $code = Code::declare('ACME_E0033', 500, 'Unsigned', 'Sign it again.', 'https://acme.example/errors');
        $refused = self::thrown(static fn(): string => Signer::sign(Algorithm::Ed25519, new Secret(''), self::MESSAGE));
        self::assertInstanceOf(CryptoError::class, $refused);

        self::assertSame([$code->code, $refused->getMessage()], [
            $refused->explain($code)->code->code,
            $refused->explain($code)->detail(),
        ]);
    }

    /** @return iterable<string, array{Closure(): mixed}> */
    public static function mistyped(): iterable
    {
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        yield 'a text to sign with' => [static fn(): string => Signer::sign(Algorithm::HmacSha256, 'whsec', '')];
        yield 'an object to sign with' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): string => Signer::sign(Algorithm::HmacSha256, new stdClass(), ''),
        ];
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        yield 'a text to check with' => [static fn(): bool => Verifier::verify(Algorithm::HmacSha256, 'whsec', '', '')];
        yield 'a private key to check with' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): bool => Verifier::verify(Algorithm::Ed25519, self::ed25519(), '', ''),
        ];
        yield 'a randomizer of another type' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): PrivateKey => PrivateKey::drawn(KeyKind::Ed25519, new stdClass()),
        ];
    }

    /** @param Closure(): mixed $call */
    #[DataProvider('mistyped')]
    public function testAValueOfAnotherTypeIsATypeError(Closure $call): void
    {
        self::assertInstanceOf(TypeError::class, self::thrown($call));
    }

    public function testAKeyIsDrawnFromPhpOrARandomizer(): void
    {
        $seeded = static fn(): PrivateKey => PrivateKey::drawn(
            KeyKind::Ed25519,
            new Randomizer(new Handed(self::SEED)),
        );
        $own = PrivateKey::drawn(KeyKind::Ed25519);
        $null = PrivateKey::drawn(KeyKind::EcP256, null);

        self::assertSame($seeded()->exposePkcs8(), self::ed25519()->exposePkcs8());
        self::assertNotSame($own->exposePkcs8(), PrivateKey::drawn(KeyKind::Ed25519)->exposePkcs8());
        self::assertSame([KeyKind::Ed25519, KeyKind::EcP256, null], [$own->kind(), $null->kind(), $own->name]);
    }

    public function testWhatARandomizerThrowsIsBeforeTheRefusal(): void
    {
        $refused = self::thrown(
            static fn(): PrivateKey => PrivateKey::drawn(KeyKind::EcP256, new Randomizer(new Handed('short'))),
        );
        self::assertInstanceOf(DrawError::class, $refused);

        self::assertSame(
            [DrawReason::Unavailable, DrawReason::Unavailable, 'unavailable'],
            [$refused->reason, $refused->reason(), $refused->kind()],
        );
        self::assertInstanceOf(RuntimeException::class, $refused->getPrevious());
        $unsupported = self::thrown(static fn(): PrivateKey => PrivateKey::drawn(KeyKind::Shared));
        self::assertInstanceOf(DrawError::class, $unsupported);
        self::assertSame([DrawReason::Unsupported, null], [$unsupported->reason, $unsupported->getPrevious()]);
    }

    /** @return iterable<string, array{int}> */
    public static function sizes(): iterable
    {
        foreach ([3072, 4096, 8192] as $bits) {
            yield "{$bits} bits" => [$bits];
        }
    }

    #[Group('slow')]
    #[DataProvider('sizes')]
    public function testAnRsaKeyOfEverySizeThatIsDrawnSignsAndIsChecked(int $bits): void
    {
        $key = PrivateKey::drawnRsa($bits);
        $public = $key->public();

        self::assertSame([KeyKind::Rsa, $bits, true], [$key->kind(), $public->bits(), $public->takes()]);
        foreach ([Algorithm::RsaPkcs1Sha512, Algorithm::RsaPssSha512] as $algorithm) {
            $signature = Signer::sign($algorithm, $key, self::MESSAGE);
            self::assertTrue(Verifier::verify($algorithm, $public, self::MESSAGE, $signature), $algorithm->value);
            self::assertFalse(Verifier::verify($algorithm, $public, 'another', $signature), $algorithm->value);
        }
    }

    public function testNoKeyIsWrittenOrSerialised(): void
    {
        $keys = [
            self::ed25519(),
            Jwk::readSecret(new Secret('{"kty":"oct","k":"c2VjcmV0"}')),
            self::ed25519()->public(),
        ];
        foreach ($keys as $key) {
            $class = new ReflectionClass($key);
            self::assertTrue($class->isFinal(), $key::class);
            self::assertFalse($class->hasMethod('__toString'), $key::class);
            try {
                serialize($key);
                self::fail($key::class . ' was serialised');
            } catch (Exception $refused) {
                self::assertSame('Serialization of \'' . $key::class . '\' is not allowed', $refused->getMessage());
            }
        }
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $made = [
            PublicKey::class => self::ed25519()->public(),
            CoseKey::class => PublicKey::fromCose(self::cose()),
            PrivateKey::class => self::ed25519(),
            Jwk::class => Jwk::readSecret(new Secret('{"kty":"oct","k":"c2VjcmV0"}')),
            DrawError::class => self::thrown(static fn(): PrivateKey => PrivateKey::drawn(KeyKind::Rsa)),
        ];
        $scope = self::class;
        foreach ($made as $class => $object) {
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
            $refused = self::thrown(static fn(): mixed => new ReflectionMethod($class, '__construct')->invoke($object));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
        foreach ([Key::class, Signer::class, Verifier::class] as $class) {
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
    }

    /** The Ed25519 key of {@see self::SEED}. */
    private static function ed25519(): PrivateKey
    {
        return PrivateKey::ed25519(new Secret(self::SEED));
    }

    /** RFC 8037's Ed25519 key as a `COSE_Key` for EdDSA, 42 bytes. */
    private static function cose(): string
    {
        $key = hex2bin('a4010103272006215820d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a');

        return $key === false ? self::fail('the key is hex') : $key;
    }

    /** The bytes base64url `text` writes. */
    private static function unbased(string $text): string
    {
        $bytes = base64_decode(strtr($text, '-_', '+/'), true);

        return $bytes === false ? self::fail("{$text} is no base64url") : $bytes;
    }

    /** @param Closure(): mixed $read */
    private static function refusal(Closure $read): Reason
    {
        $refused = self::thrown($read);
        self::assertInstanceOf(KeyError::class, $refused);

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
