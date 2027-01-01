<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionExtension;

/**
 * What holds of every class the extension registers, so that a class it adds is held to it at once:
 * it is final, an application makes one by a public constructor alone, and no property is written
 * that it does not declare. {@see NothingPrintsTest::everyClass()} makes an object of each, and
 * {@see Printing::printed()} holds that none is serialised.
 */
final class EveryClassTest extends TestCase
{
    /** @return array<string, array{class-string}> */
    public static function classes(): array
    {
        $classes = [];
        foreach ((new ReflectionExtension('lunarlight'))->getClassNames() as $class) {
            if (!enum_exists($class) && !interface_exists($class)) {
                $classes[$class] = [$class];
            }
        }

        return $classes;
    }

    /** @return array<string, array{class-string}> */
    public static function unmade(): array
    {
        return array_filter(
            self::classes(),
            static fn(array $row): bool => (new ReflectionClass($row[0]))->getConstructor()?->isPublic() === false,
        );
    }

    /** @return array<string, array{Closure(): object}> */
    public static function objects(): array
    {
        $objects = [];
        foreach (NothingPrintsTest::everyClass() as $class => $row) {
            if ($row[0] instanceof Closure) {
                $objects[$class] = [$row[0]];
            }
        }

        return $objects;
    }

    /** @param class-string $class */
    #[DataProvider('classes')]
    public function testItIsFinal(string $class): void
    {
        self::assertTrue((new ReflectionClass($class))->isFinal());
    }

    /** @param class-string $class */
    #[DataProvider('unmade')]
    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(string $class): void
    {
        $scope = self::class;
        $refused = Printing::thrown(static fn(): object => new $class());

        self::assertSame("Call to private {$class}::__construct() from scope {$scope}", $refused->getMessage());
    }

    /** @param Closure(): object $made */
    #[DataProvider('objects')]
    public function testAPropertyItDoesNotDeclareIsNotWritten(Closure $made): void
    {
        $object = $made();
        $property = 'more';
        $refused = Printing::thrown(static function () use ($object, $property): void {
            // @phpstan-ignore property.dynamicName (a property no class declares, written to be refused)
            $object->{$property} = 1;
        });

        self::assertSame('Cannot create dynamic property ' . $object::class . '::$more', $refused->getMessage());
    }
}
