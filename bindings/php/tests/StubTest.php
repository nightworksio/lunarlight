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
 * `Lunarlight\Native\<Component>\`. A component too large for one file has a file for each of its
 * parts, `<component>-<part>.stub.php`, so the name before the dash is the component's.
 */
final class StubTest extends TestCase
{
    /** The stubs, a file for each component the extension carries, or for each of its parts, named for it. */
    private const string STUBS = '/packages/php/lunarlight/stubs';

    /** A class of the extension, its component's name in the first group, as its stub is named. */
    private const string COMPONENT = '/^Lunarlight\\\\(?:Native\\\\)?(\\w+)\\\\/';

    public function testTheStubsDeclareWhatTheExtensionRegisters(): void
    {
        $stubs = glob(\dirname(__DIR__, 3) . self::STUBS . '/*.stub.php');
        self::assertIsArray($stubs);
        self::assertNotSame([], $stubs);
        $declaration = __DIR__ . '/declared.php';
        // The stubs declare the extension's classes, so they are read by a PHP without the extension.
        // A class of one component may implement an interface of another, so a component's stubs are
        // read when a class of it is first named, and each class is of the component whose stub
        // declares it.
        $script = \sprintf(
            '$of = require %1$s; $stubs = %2$s;'
                . ' spl_autoload_register(static function (string $class) use ($stubs): void {'
                . ' if (preg_match(%3$s, $class, $match) === 1) {'
                . ' $component = strtolower($match[1]);'
                . ' foreach ($stubs as $stub) { if (strtok(basename($stub, ".stub.php"), "-") === $component) {'
                . ' require_once $stub; } } } });'
                . ' foreach ($stubs as $stub) { require_once $stub; } $declared = [];'
                . ' foreach ([...get_declared_classes(), ...get_declared_interfaces()] as $class) {'
                . ' $reflected = new ReflectionClass($class); if ($reflected->isInternal()) { continue; }'
                . ' $declared[$class] = [strtok(basename((string) $reflected->getFileName(), ".stub.php"), "-"),'
                . ' $of($reflected)]; }'
                . ' echo json_encode($declared);',
            var_export($declaration, true),
            var_export($stubs, true),
            var_export(self::COMPONENT, true),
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
