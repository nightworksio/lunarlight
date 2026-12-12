<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionExtension;

/**
 * The stubs of `nightworksio/lunarlight`, which an analysis reads, declare what the extension
 * registers, a file for each component: each class, enum and interface, and of each the class it
 * extends, the interfaces it implements, an enum's cases by their values, the names of its public
 * properties, and each method's name, whether it is static, and its parameters by name, in order,
 * whether each may be left out, and whether each is a `SensitiveParameter`, which no trace shows.
 * A file declares the classes of its own component alone, under `Lunarlight\<Component>\` or
 * `Lunarlight\Native\<Component>\`.
 */
final class StubTest extends TestCase
{
    /** The stubs, a file for each component the extension carries, named for it. */
    private const string STUBS = '/packages/php/lunarlight/stubs';

    public function testTheStubsDeclareWhatTheExtensionRegisters(): void
    {
        $stubs = glob(\dirname(__DIR__, 3) . self::STUBS . '/*.stub.php');
        self::assertIsArray($stubs);
        self::assertNotSame([], $stubs);
        $declaration = __DIR__ . '/declared.php';
        // The stubs declare the extension's classes, so they are read by a PHP without the extension.
        $script = \sprintf(
            '$of = require %1$s; $declared = []; foreach (%2$s as $stub) { $before = %3$s; require $stub;'
                . ' foreach (array_diff(%3$s, $before) as $class) {'
                . ' $declared[$class] = [basename($stub, \'.stub.php\'), $of(new ReflectionClass($class))]; } }'
                . ' echo json_encode($declared);',
            var_export($declaration, true),
            var_export($stubs, true),
            '[...get_declared_classes(), ...get_declared_interfaces()]',
        );
        $output = [];
        exec(implode(' ', array_map(escapeshellarg(...), [PHP_BINARY, '-n', '-r', $script])), $output, $status);
        self::assertSame(0, $status, implode("\n", $output));
        $declared = json_decode(implode('', $output), true, flags: JSON_THROW_ON_ERROR);
        self::assertIsArray($declared);

        $registered = (new ReflectionExtension('lunarlight'))->getClassNames();
        sort($registered);
        $named = array_keys($declared);
        sort($named);
        self::assertSame($registered, $named, 'the stubs declare each class the extension registers, and no other');

        $of = require $declaration;
        self::assertInstanceOf(Closure::class, $of);
        foreach ($declared as $class => $stubbed) {
            self::assertIsArray($stubbed);
            [$component, $declaration] = $stubbed;
            self::assertIsString($component);
            self::assertTrue(class_exists($class) || interface_exists($class), (string) $class);
            self::assertSame($component, $this->component($class), "{$class} is declared in {$component}'s stub");
            self::assertSame($declaration, $of(new ReflectionClass($class)), $class);
        }
    }

    /** The component a class of the extension is of, by its namespace, as its stub is named. */
    private function component(string $class): string
    {
        self::assertSame(1, preg_match('/^Lunarlight\\\\(?:Native\\\\)?(\w+)\\\\/', $class, $match), $class);

        return strtolower($match[1]);
    }
}
