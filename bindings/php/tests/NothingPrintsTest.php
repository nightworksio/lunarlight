<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Tests\Support\Shown;
use PHPUnit\Framework\TestCase;
use ReflectionExtension;

/**
 * Nothing the extension holds can be printed (AGENTS.md rule 3). Each component's
 * `<Component>PrintsNothingTest` makes every class of it the extension registers, holding a
 * credential wherever it can hold one, and prints it by `var_dump`, `print_r`, `var_export`,
 * `debug_zval_dump`, `json_encode`, a cast to an array and the trace of a call it is handed to,
 * none of which may show it, and `serialize` refuses it. A plain value it shows as a read-only
 * property; only what holds a credential is behind a method.
 *
 * This test holds that every class is made in one of them, so that a component joins with a test
 * of its own and no list here grows. Each component's NoTraceShowsTest reads its refusals.
 */
final class NothingPrintsTest extends TestCase
{
    /** The test of each component, by the name its file ends in. */
    private const string TESTS = '/*PrintsNothingTest.php';

    /**
     * Every class the extension registers objects of, as the tests of the components make them: an
     * enum and an interface are left out. Each row is a table's: what makes an object of the class,
     * or `null` for a class of static methods alone, then the texts it holds, a {@see Shown} for one
     * it shows on purpose, and none for a class that takes no text.
     *
     * @return array<string, non-empty-list<(Closure(): object)|Shown|string|null>>
     */
    public static function everyClass(): array
    {
        $tests = glob(__DIR__ . self::TESTS);
        self::assertIsArray($tests);
        $all = [];
        foreach ($tests as $test) {
            $class = __NAMESPACE__ . '\\' . basename($test, '.php');
            self::assertTrue(method_exists($class, 'made'), $class);
            /** @var array<string, non-empty-list<(Closure(): object)|Shown|string|null>> $made */
            $made = $class::made();
            $all = [...$all, ...$made];
        }

        return $all;
    }

    public function testEveryClassTheExtensionRegistersIsMadeOrIsAnEnumOrAnInterface(): void
    {
        $made = array_keys(self::everyClass());
        sort($made);
        $registered = array_values(array_filter(
            (new ReflectionExtension('lunarlight'))->getClassNames(),
            static fn(string $class): bool => !enum_exists($class) && !interface_exists($class),
        ));
        sort($registered);
        self::assertSame($registered, $made);
    }
}
