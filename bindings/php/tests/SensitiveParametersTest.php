<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionExtension;
use ReflectionMethod;
use ReflectionParameter;
use SensitiveParameter;
use SensitiveParameterValue;
use UnitEnum;

/**
 * What a `SensitiveParameter` is handed is withheld from a trace, in every method of every class
 * the extension registers, so that a method it adds is held to it at once: each is called with a
 * text in every such parameter and one argument too many, which it refuses whatever it does, and
 * the frame of the call holds no such text. What a method refuses of its own accord is said in
 * words of its own, which each component's `<Component>NoTraceShowsTest` reads, and every component
 * with such a parameter has that test, or is named here with why it needs none.
 */
final class SensitiveParametersTest extends TestCase
{
    /** The components that refuse nothing they are handed as a text, each with why. */
    private const array REFUSES_NO_TEXT = [
        'prose' => 'it reads any text, and says what it is',
        'shown' => 'it shows any text, and refuses a count of columns alone',
    ];

    /**
     * What makes an object of each class, read once for every method.
     *
     * @var array<string, mixed>|null
     */
    private static ?array $made = null;

    /** @return array<string, array{class-string, string}> */
    public static function methods(): array
    {
        $methods = [];
        foreach ((new ReflectionExtension('lunarlight'))->getClassNames() as $class) {
            if (interface_exists($class)) {
                continue;
            }
            foreach ((new ReflectionClass($class))->getMethods(ReflectionMethod::IS_PUBLIC) as $method) {
                // One that takes every argument left is never handed one too many.
                if ($method->class === $class && !$method->isVariadic() && self::sensitive($method) !== []) {
                    $methods["{$class}::{$method->name}"] = [$class, $method->name];
                }
            }
        }

        return $methods;
    }

    /** @param class-string $class */
    #[DataProvider('methods')]
    public function testATraceWithholdsWhatASensitiveParameterIsHanded(string $class, string $name): void
    {
        $method = new ReflectionMethod($class, $name);
        $arguments = array_fill(0, $method->getNumberOfParameters() + 1, 'handed');
        $call = match (true) {
            $method->isConstructor() => static fn(): object => new $class(...$arguments),
            $method->isStatic() => static fn(): mixed => $method->invokeArgs(null, $arguments),
            default => self::on(self::object($class), $method, $arguments),
        };
        $previous = ini_set('zend.exception_ignore_args', '0');
        try {
            $refused = Printing::thrown($call);
        } finally {
            ini_set('zend.exception_ignore_args', (string) $previous);
        }

        self::assertInstanceOf(ArgumentCountError::class, $refused);
        $frame = $refused->getTrace()[0];
        self::assertSame([$class, $name], [$frame['class'] ?? null, $frame['function']]);
        foreach (self::sensitive($method) as $at) {
            self::assertInstanceOf(SensitiveParameterValue::class, $frame['args'][$at] ?? null, "argument {$at}");
        }
    }

    public function testEveryComponentWithSuchAParameterHasATestOfItsRefusals(): void
    {
        $tests = glob(__DIR__ . '/*NoTraceShowsTest.php');
        self::assertIsArray($tests);
        $tested = array_map(
            static fn(string $test): string => strtolower(basename($test, 'NoTraceShowsTest.php')),
            $tests,
        );
        $components = array_values(array_unique(array_map(
            static fn(array $row): string => strtolower(explode('\\', $row[0])[1] ?? ''),
            array_values(self::methods()),
        )));
        $named = array_keys(self::REFUSES_NO_TEXT);

        self::assertSame([], array_diff($components, $tested, $named), 'these have no test of their refusals');
        self::assertSame([], array_intersect($tested, $named), 'these are named as needing no test and have one');
    }

    /**
     * Where the parameters of `method` that are a `SensitiveParameter` stand.
     *
     * @return list<int>
     */
    private static function sensitive(ReflectionMethod $method): array
    {
        $sensitive = array_filter(
            $method->getParameters(),
            static fn(ReflectionParameter $parameter): bool =>
                $parameter->getAttributes(SensitiveParameter::class) !== [],
        );

        return array_values(array_map(
            static fn(ReflectionParameter $parameter): int => $parameter->getPosition(),
            $sensitive,
        ));
    }

    /**
     * A call of `method` on `object` with `arguments`.
     *
     * @param list<string> $arguments
     *
     * @return Closure(): mixed
     */
    private static function on(object $object, ReflectionMethod $method, array $arguments): Closure
    {
        return static fn(): mixed => $method->invokeArgs($object, $arguments);
    }

    /** An object of `class`: a case of an enum, or what the test of its printing makes. */
    private static function object(string $class): object
    {
        if (is_a($class, UnitEnum::class, true)) {
            return $class::cases()[0];
        }
        self::$made ??= array_map(static fn(array $row): mixed => $row[0], NothingPrintsTest::everyClass());
        $made = self::$made[$class] ?? null;
        self::assertInstanceOf(Closure::class, $made, "no test makes a {$class}");

        $object = $made();
        self::assertIsObject($object);

        return $object;
    }
}
