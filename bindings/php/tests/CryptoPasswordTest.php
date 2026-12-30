<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Exception;
use Lunarlight\Crypto\Hashing;
use Lunarlight\Crypto\PasswordError;
use Lunarlight\Crypto\PasswordHash;
use Lunarlight\Crypto\PasswordLimits;
use Lunarlight\Crypto\PasswordReason;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Said;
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
 * A password's hash in `Lunarlight\Crypto\` beyond what the vectors ask: its bounds and its floor
 * held to `tables.json`, a hash below the floor made only by name, a salt drawn from a randomizer, a
 * hash that shows how it was made and nothing of itself, each refusal explained as the crate
 * explains it, and only the extension makes an object of any of them.
 */
final class CryptoPasswordTest extends TestCase
{
    public function testTheBoundsAndTheFloorAreTheCratesTables(): void
    {
        /**
         * @var array{
         *     salt_length: int,
         *     most_bcrypt_bytes: int,
         *     fewest_password_chars: int,
         *     most_password_bytes: int,
         *     qt_iterations: int,
         *     most_written_bytes: int,
         *     floor: array{argon2id_work: int, bcrypt_cost: int, qt_iterations: int},
         *     argon2id: array{lanes: int, memory: int, passes: int},
         *     bcrypt_cost: int,
         *     limits: array{cost: int, lanes: int, memory: int, passes: int},
         * } $password
         */
        $password = Tables::of('crypto')['PASSWORD'];
        $owasp = Hashing::argon2id();
        $limits = new PasswordLimits();

        self::assertSame(
            [
                $password['salt_length'],
                $password['most_bcrypt_bytes'],
                $password['fewest_password_chars'],
                $password['most_password_bytes'],
                $password['qt_iterations'],
                $password['most_written_bytes'],
                $password['floor']['argon2id_work'],
                $password['floor']['bcrypt_cost'],
                $password['floor']['qt_iterations'],
                $password['argon2id'],
                $password['bcrypt_cost'],
                $password['limits'],
            ],
            [
                PasswordHash::SALT_LENGTH,
                PasswordHash::MOST_BCRYPT_BYTES,
                PasswordHash::FEWEST_PASSWORD_CHARS,
                PasswordHash::MOST_PASSWORD_BYTES,
                PasswordHash::QT_ITERATIONS,
                PasswordHash::MOST_WRITTEN_BYTES,
                Hashing::FLOOR_ARGON2_WORK,
                Hashing::FLOOR_BCRYPT_COST,
                Hashing::FLOOR_QT_ITERATIONS,
                ['lanes' => $owasp->lanes(), 'memory' => $owasp->memory(), 'passes' => $owasp->passes()],
                Hashing::bcrypt()->cost(),
                [
                    'cost' => $limits->mostCost(),
                    'lanes' => $limits->mostLanes(),
                    'memory' => $limits->mostMemory(),
                    'passes' => $limits->mostPasses(),
                ],
            ],
        );
        self::assertSame(PasswordHash::QT_ITERATIONS, Hashing::qtPbkdf2Sha512()->iterations());
        $moved = $limits->memory(1)->passes(2)->lanes(3)->cost(4);
        self::assertSame(
            [1, 2, 3, 4],
            [$moved->mostMemory(), $moved->mostPasses(), $moved->mostLanes(), $moved->mostCost()],
        );
        self::assertSame($password['limits']['memory'], $limits->mostMemory(), 'each bound is answered anew');
    }

    public function testAHashBelowTheFloorIsMadeOnlyByName(): void
    {
        $cheap = Hashing::argon2id(64, 1, 1);
        $password = new Secret('correct horse battery staple');
        $salt = str_repeat("\x07", PasswordHash::SALT_LENGTH);

        self::assertSame([false, true], [$cheap->meetsFloor(), $cheap->floored()]);
        $refused = self::thrown(static fn(): mixed => PasswordHash::salted($cheap, $password, $salt));
        self::assertInstanceOf(PasswordError::class, $refused);
        self::assertSame(
            [PasswordReason::BelowFloor, PasswordReason::BelowFloor, 'below_floor'],
            [$refused->reason, $refused->reason(), $refused->kind()],
        );
        self::assertContains('crypto.password.below_floor', Said::ids($refused->said()));
        $below = $cheap->belowFloor();
        self::assertSame([false, false, true], [$below->meetsFloor(), $below->floored(), $cheap->floored()]);
        $made = PasswordHash::salted($below, $password, $salt);
        self::assertTrue($made->verifies($password));
        self::assertFalse($made->verifies(new Secret('Correct horse battery staple')));
        self::assertSame([false, true], [$made->hashing()->meetsFloor(), $made->hashing()->floored()]);
        self::assertSame(
            ['name' => 'argon2id', 'memory' => 64, 'passes' => 1, 'lanes' => 1, 'floored' => false],
            $below->__debugInfo(),
        );
        self::assertSame(['name' => 'bcrypt', 'cost' => 10, 'floored' => true], Hashing::bcrypt()->__debugInfo());
        self::assertSame(
            ['name' => 'qt-pbkdf2-sha512', 'iterations' => 10000, 'floored' => true],
            Hashing::qtPbkdf2Sha512(10000)->__debugInfo(),
        );
        self::assertSame([null, null, null, 4, null], self::parameters(Hashing::bcrypt(4)));
        self::assertSame([null, null, null, null, 1], self::parameters(Hashing::qtPbkdf2Sha512(1)));
        self::assertSame([19456, 2, 1, null, null], self::parameters(Hashing::argon2id()));
    }

    public function testASaltIsDrawnFromTheRandomizerItIsHanded(): void
    {
        $hashing = Hashing::bcrypt(4)->belowFloor();
        $password = new Secret('correct horse battery staple');
        $salt = str_repeat("\x01", PasswordHash::SALT_LENGTH);

        $handed = PasswordHash::make($hashing, $password, new Randomizer(new Handed($salt)));
        self::assertTrue($handed->sameAs(PasswordHash::salted($hashing, $password, $salt)));
        $own = PasswordHash::make($hashing, $password);
        self::assertTrue($own->verifies($password));
        self::assertFalse($own->sameAs($handed));
        $refused = self::thrown(
            static fn(): mixed => PasswordHash::make($hashing, $password, new Randomizer(new Handed('short'))),
        );
        self::assertInstanceOf(PasswordError::class, $refused);
        self::assertSame(PasswordReason::Unsalted, $refused->reason);
        self::assertInstanceOf(RuntimeException::class, $refused->getPrevious());
        $other = self::thrown(
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): mixed => PasswordHash::make($hashing, $password, new stdClass()),
        );
        self::assertInstanceOf(TypeError::class, $other);
    }

    public function testAHashShowsHowItWasMadeAndNothingOfItself(): void
    {
        $hashing = Hashing::bcrypt(4)->belowFloor();
        $password = new Secret('correct horse battery staple');
        $made = PasswordHash::salted($hashing, $password, str_repeat("\x01", PasswordHash::SALT_LENGTH));
        $written = $made->written();

        self::assertSame(['name' => 'bcrypt', 'cost' => 4], $made->__debugInfo());
        self::assertStringNotContainsString($written->expose(), print_r($made, true));
        self::assertStringNotContainsString($written->expose(), var_export($made->__debugInfo(), true));
        self::assertSame('[REDACTED]', (string) $written);
        self::assertTrue(PasswordHash::read($written->expose())->sameAs($made));
    }

    public function testWhatIsRefusedSaysWhyAndExplainsItselfAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0039', 400, 'No hash', 'Ask again.', 'https://acme.example/errors');
        $bcrypt = Hashing::bcrypt(4)->belowFloor();
        $salt = str_repeat("\x01", PasswordHash::SALT_LENGTH);
        $refusals = [
            'malformed' => static fn(): mixed => PasswordHash::read('plain'),
            'too_costly' => static fn(): mixed => PasswordHash::read(
                '$2b$04$..CA.uOD/eaGAOmJB.yMBuaOWmnNUFfwORoH..MfuhEhaBiFsYEfG',
                new PasswordLimits()->cost(3),
            ),
            'invalid' => static fn(): mixed => PasswordHash::salted($bcrypt, new Secret('a'), 'short'),
            'too_long' => static fn(): mixed => PasswordHash::salted($bcrypt, new Secret(str_repeat('a', 73)), $salt),
            'nul_byte' => static fn(): mixed => PasswordHash::salted($bcrypt, new Secret("a\0b"), $salt),
        ];
        foreach ($refusals as $kind => $refusal) {
            $refused = self::thrown($refusal);
            self::assertInstanceOf(PasswordError::class, $refused, $kind);
            self::assertSame([PasswordReason::from($kind), $kind], [$refused->reason(), $refused->kind()]);
            self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
            self::assertNull($refused->getPrevious());
        }

        $values = [
            static fn(): mixed => Hashing::argon2id(-1),
            static fn(): mixed => Hashing::argon2id(null, -1),
            static fn(): mixed => Hashing::argon2id(null, null, 1 << 32),
            static fn(): mixed => Hashing::bcrypt(-1),
            static fn(): mixed => Hashing::qtPbkdf2Sha512(-1),
            static fn(): mixed => new PasswordLimits()->memory(-1),
            static fn(): mixed => new PasswordLimits()->passes(-1),
            static fn(): mixed => new PasswordLimits()->lanes(-1),
            static fn(): mixed => new PasswordLimits()->cost(-1),
            static fn(): mixed => PasswordHash::read('plain', null, -1),
            static fn(): mixed => PasswordHash::salted($bcrypt, new Secret("\xFF"), $salt),
        ];
        foreach ($values as $at => $value) {
            self::assertInstanceOf(ValueError::class, self::thrown($value), (string) $at);
        }
        $made = PasswordHash::salted($bcrypt, new Secret('a'), $salt);
        $unread = self::thrown(static fn(): mixed => $made->verifies(new Secret("\xFF")));
        self::assertInstanceOf(ValueError::class, $unread);
    }

    public function testNoHashIsSerialisedAndOnlyTheExtensionMakesOne(): void
    {
        $hashing = Hashing::bcrypt(4)->belowFloor();
        $objects = [
            Hashing::class => $hashing,
            PasswordLimits::class => new PasswordLimits(),
            PasswordHash::class => PasswordHash::salted($hashing, new Secret('a'), str_repeat("\x01", 16)),
            PasswordError::class => self::thrown(static fn(): mixed => PasswordHash::read('plain')),
        ];
        $scope = self::class;
        foreach ($objects as $class => $object) {
            $reflected = new ReflectionClass($class);
            self::assertTrue($reflected->isFinal(), $class);
            self::assertSame($object instanceof Throwable, $reflected->hasMethod('__toString'), $class);
            try {
                serialize($object);
                self::fail("{$class} was serialised");
            } catch (Exception $refused) {
                self::assertSame("Serialization of '{$class}' is not allowed", $refused->getMessage());
            }
            if ($object instanceof PasswordLimits) {
                continue;
            }
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
        $made = [Hashing::class => $hashing, PasswordHash::class => $objects[PasswordHash::class]];
        foreach ($made as $class => $object) {
            $constructor = new ReflectionMethod($class, '__construct');
            $refused = self::thrown(static fn(): mixed => $constructor->invoke($object));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }

    /**
     * The parameters `hashing` answers: Argon2id's memory, passes and lanes, bcrypt's cost and Qt's
     * iterations, null where it has none.
     *
     * @return list<?int>
     */
    private static function parameters(Hashing $hashing): array
    {
        return [
            $hashing->memory(),
            $hashing->passes(),
            $hashing->lanes(),
            $hashing->cost(),
            $hashing->iterations(),
        ];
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
