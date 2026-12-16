<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Exception;
use Lunarlight\Crypto\BundleError;
use Lunarlight\Crypto\BundleReason;
use Lunarlight\Crypto\Bundling;
use Lunarlight\Crypto\Certificate;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\Named;
use Lunarlight\Crypto\Pkcs12;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\SelfSigned;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use Random\Randomizer;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use stdClass;
use Throwable;
use TypeError;
use ValueError;

/**
 * A PKCS#12 bundle in `Lunarlight\Crypto\` beyond what the vectors ask: its bounds held to
 * `tables.json` of `crypto-rustcrypto`, a bundling that shows the password's redaction alone, a
 * bundle answered as a secret named as its key, a bundle below the floor written only by name, each
 * refusal said, and only the extension makes an object of any of them.
 */
final class CryptoPkcs12Test extends TestCase
{
    public function testTheBoundsAreTheAdaptersTables(): void
    {
        /** @var array{floor_iterations: int, iterations: int, most_iterations: int, salt_length: int} $pkcs12 */
        $pkcs12 = Tables::of('crypto-rustcrypto')['PKCS12'];

        self::assertSame(
            [$pkcs12['iterations'], $pkcs12['floor_iterations'], $pkcs12['most_iterations'], $pkcs12['salt_length']],
            [Pkcs12::ITERATIONS, Pkcs12::FLOOR_ITERATIONS, Pkcs12::MOST_ITERATIONS, Pkcs12::SALT_LENGTH],
        );
    }

    public function testABundlingShowsThePasswordsRedactionAlone(): void
    {
        $bundling = Bundling::of(new Secret('correct horse', 'BUNDLE_PASSWORD'));
        $named = $bundling->named('localhost')->iterated(20000);
        $below = $named->belowFloor();

        self::assertSame(
            [null, Pkcs12::ITERATIONS, true],
            [$bundling->name(), $bundling->iterations(), $bundling->floored()],
        );
        self::assertSame(['localhost', 20000, true], [$named->name(), $named->iterations(), $named->floored()]);
        self::assertSame([false, true], [$below->floored(), $named->floored()]);
        self::assertSame(
            ['password' => '[REDACTED:BUNDLE_PASSWORD]', 'name' => null, 'iterations' => 10000, 'floored' => true],
            $bundling->__debugInfo(),
        );
        self::assertStringNotContainsString('correct horse', print_r($below, true));
        self::assertStringNotContainsString('correct horse', var_export($below->__debugInfo(), true));
    }

    public function testABundleIsASecretNamedAsItsKey(): void
    {
        $key = PrivateKey::ed25519(new Secret(str_repeat("\x07", 32), 'TLS_KEY'));
        $certificate = self::certificate($key);
        $bundling = Bundling::of(new Secret(''));
        $drawn = static fn(): Randomizer => new Randomizer(new Handed(str_repeat("\x01", 5 * Pkcs12::SALT_LENGTH)));

        $bundle = Pkcs12::bundled($certificate, $key, $bundling, $drawn());
        self::assertSame(['TLS_KEY', '[REDACTED:TLS_KEY]'], [$bundle->name, (string) $bundle]);
        self::assertSame($bundle->expose(), Pkcs12::bundled($certificate, $key, $bundling, $drawn())->expose());
        self::assertNotSame($bundle->expose(), Pkcs12::bundled($certificate, $key, $bundling)->expose());
        self::assertSame("\x30", $bundle->expose()[0]);
        $cheap = $bundling->iterated(1);
        $refused = self::thrown(static fn(): mixed => Pkcs12::bundled($certificate, $key, $cheap, $drawn()));
        self::assertInstanceOf(BundleError::class, $refused);
        self::assertSame(
            [BundleReason::BelowFloor, BundleReason::BelowFloor, 'below_floor'],
            [$refused->reason, $refused->reason(), $refused->kind()],
        );
        self::assertNotSame('', Pkcs12::bundled($certificate, $key, $cheap->belowFloor(), $drawn())->expose());
    }

    public function testWhatIsRefusedSaysWhy(): void
    {
        $key = PrivateKey::drawn(KeyKind::Ed25519);
        $certificate = self::certificate($key);
        $bundling = Bundling::of(new Secret('p'));
        $refusals = [
            'iterations' => [$key, $bundling->iterated(Pkcs12::MOST_ITERATIONS + 1)],
            'name' => [$key, $bundling->named('')],
            'unpaired' => [PrivateKey::drawn(KeyKind::Ed25519), $bundling],
        ];
        foreach ($refusals as $kind => [$paired, $asked]) {
            $refused = self::thrown(static fn(): mixed => Pkcs12::bundled($certificate, $paired, $asked));
            self::assertInstanceOf(BundleError::class, $refused, $kind);
            self::assertSame([BundleReason::from($kind), $kind], [$refused->reason, $refused->kind()]);
            self::assertNotSame('', $refused->getMessage());
            self::assertNull($refused->getPrevious());
        }

        $short = self::thrown(
            static fn(): mixed => Pkcs12::bundled($certificate, $key, $bundling, new Randomizer(new Handed('short'))),
        );
        self::assertInstanceOf(CryptoError::class, $short);
        self::assertSame([Failure::Unsealable, 'unsealable'], [$short->failure, $short->kind()]);
        self::assertInstanceOf(RuntimeException::class, $short->getPrevious());
        $other = self::thrown(
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => Pkcs12::bundled($certificate, $key, $bundling, new stdClass()),
        );
        self::assertInstanceOf(TypeError::class, $other);
        self::assertInstanceOf(ValueError::class, self::thrown(static fn(): mixed => $bundling->iterated(-1)));
        self::assertInstanceOf(ValueError::class, self::thrown(static fn(): mixed => Bundling::of(new Secret("\xFF"))));
    }

    public function testNoBundlingIsSerialisedAndOnlyTheExtensionMakesOne(): void
    {
        $bundling = Bundling::of(new Secret('p'));
        $objects = [
            Bundling::class => $bundling,
            Pkcs12::class => null,
            BundleError::class => self::thrown(
                static fn(): mixed => Pkcs12::bundled(
                    self::certificate(PrivateKey::drawn(KeyKind::Ed25519)),
                    PrivateKey::drawn(KeyKind::Ed25519),
                    $bundling,
                ),
            ),
        ];
        $scope = self::class;
        foreach ($objects as $class => $object) {
            $reflected = new ReflectionClass($class);
            self::assertTrue($reflected->isFinal(), $class);
            self::assertSame($object instanceof Throwable, $reflected->hasMethod('__toString'), $class);
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
            if ($object === null) {
                continue;
            }
            try {
                serialize($object);
                self::fail("{$class} was serialised");
            } catch (Exception $refused) {
                self::assertSame("Serialization of '{$class}' is not allowed", $refused->getMessage());
            }
        }
        $constructor = new ReflectionMethod(Bundling::class, '__construct');
        $refused = self::thrown(static fn(): mixed => $constructor->invoke($bundling));
        self::assertSame(
            [Error::class, 'the object is not made: only the extension makes one'],
            [$refused::class, $refused->getMessage()],
        );
    }

    /** A certificate `key` signs for itself, for localhost. */
    private static function certificate(PrivateKey $key): Certificate
    {
        return SelfSigned::of([Named::dns('localhost')])->sign($key);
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
