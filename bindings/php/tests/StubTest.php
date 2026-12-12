<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use PHPUnit\Framework\TestCase;
use ReflectionClass;

/**
 * `lunarlight.stub.php`, which the packages are analysed with, declares what the extension
 * registers: each class it declares, each method's name, whether it is static, and its
 * parameters by name, in order, and whether each may be left out.
 */
final class StubTest extends TestCase
{
    public function testTheStubDeclaresWhatTheExtensionRegisters(): void
    {
        $stub = \dirname(__DIR__) . '/lunarlight.stub.php';
        $methods = __DIR__ . '/methods.php';
        // The stub declares the extension's classes, so it is read by a PHP without the extension.
        $script = \sprintf(
            '$methods = require %s; $before = get_declared_classes(); require %s; $declared = [];'
                . ' foreach (array_diff(get_declared_classes(), $before) as $class) {'
                . ' $declared[$class] = $methods(new ReflectionClass($class)); } echo json_encode($declared);',
            var_export($methods, true),
            var_export($stub, true),
        );
        $output = [];
        exec(implode(' ', array_map(escapeshellarg(...), [PHP_BINARY, '-n', '-r', $script])), $output, $status);
        self::assertSame(0, $status, implode("\n", $output));
        $declared = json_decode(implode('', $output), true, flags: JSON_THROW_ON_ERROR);
        self::assertIsArray($declared);
        self::assertNotEmpty($declared);

        $registered = require $methods;
        foreach ($declared as $class => $declaredMethods) {
            // The guard build alone registers `Guard`, for the packages' guard runs; the suite
            // runs against the build a release carries, which has none.
            if ($class === 'Lunarlight\\Native\\Guard' && !class_exists($class)) {
                continue;
            }
            self::assertTrue(class_exists($class), "{$class} is registered");
            $own = $registered(new ReflectionClass($class));
            self::assertIsArray($declaredMethods);
            foreach ($declaredMethods as $name => $method) {
                self::assertSame($method, $own[$name] ?? null, "{$class}::{$name}");
            }
        }
    }
}
