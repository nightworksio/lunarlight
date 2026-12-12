<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionExtension;

/**
 * `lunarlight.stub.php`, which an analysis reads, declares what the extension registers: each
 * class, enum and interface, and of each the class it extends, the interfaces it implements,
 * an enum's cases by their values, the names of its public properties, and each method's name,
 * whether it is static, and its parameters by name, in order, whether each may be left out, and
 * whether each is a `SensitiveParameter`, which no trace shows.
 */
final class StubTest extends TestCase
{
    public function testTheStubDeclaresWhatTheExtensionRegisters(): void
    {
        $stub = \dirname(__DIR__) . '/lunarlight.stub.php';
        $declaration = __DIR__ . '/declared.php';
        // The stub declares the extension's classes, so it is read by a PHP without the extension.
        $script = \sprintf(
            '$of = require %1$s; $before = %3$s; require %2$s; $declared = [];'
                . ' foreach (array_diff(%3$s, $before) as $class) {'
                . ' $declared[$class] = $of(new ReflectionClass($class)); } echo json_encode($declared);',
            var_export($declaration, true),
            var_export($stub, true),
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
        self::assertSame($registered, $named, 'the stub declares each class the extension registers, and no other');

        $of = require $declaration;
        self::assertInstanceOf(Closure::class, $of);
        foreach ($declared as $class => $declaration) {
            self::assertTrue(class_exists($class) || interface_exists($class), (string) $class);
            self::assertSame($declaration, $of(new ReflectionClass($class)), $class);
        }
    }
}
