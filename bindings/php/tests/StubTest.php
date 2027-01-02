<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Problem\Refusal;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionExtension;

/**
 * The stubs of `nightworksio/lunarlight`, which an analysis reads, declare what the extension
 * registers, a file for each component: each class, enum and interface, and of each the class it
 * extends, the interfaces it implements, whether it is final, its constants and an enum's cases by
 * their values, the names of its public properties, and each method's name, whether it is static,
 * and its parameters by name, in order, whether each may be left out, and whether each is a
 * `SensitiveParameter`, which no trace shows (`declared.php`). What a method takes and answers is
 * of the type the extension declares, or of a narrower one: a stub says `Clock|ClockInterface|null`
 * of a parameter the extension declares `mixed` and checks itself. A property's type and a default's
 * value are the stub's own.
 * A file declares the classes of its own component alone, under `Lunarlight\<Component>\`. A
 * component too large for one file has a file for each of its parts, `<component>-<part>.stub.php`,
 * so the name before the dash is the component's.
 *
 * A build may leave a component out, or a part of one that a feature of its own adds, and registers
 * `LUNARLIGHT_<COMPONENT>_VERSION` for each it carries. So the stubs of what the build carries are
 * held to it, and a class of them implements an interface of a component the build leaves out, and
 * that interface's methods, only where the build carries that component too.
 */
final class StubTest extends TestCase
{
    /** The stubs, a file for each component the extension carries, or for each of its parts, named for it. */
    private const string STUBS = '/packages/php/lunarlight/stubs';

    /** A class of the extension, its component's name in the first group, as its stub is named. */
    private const string COMPONENT = '/^Lunarlight\\\\(\\w+)\\\\/';

    /** The stubs of a part that a feature of its own adds, by the name the build registers it under. */
    private const array PARTS = [
        'crypto-pkcs12' => 'CRYPTO_RUSTCRYPTO',
        'egress-tokio' => 'EGRESS_TOKIO',
        'webhook-sign' => 'WEBHOOK_SIGN',
    ];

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
                . ' $declared[$class] = [basename((string) $reflected->getFileName(), ".stub.php"),'
                . ' $of($reflected)]; }'
                . ' echo json_encode($declared);',
            var_export($declaration, true),
            var_export($stubs, true),
            var_export(self::COMPONENT, true),
        );
        $output = [];
        exec(implode(' ', array_map(escapeshellarg(...), [PHP_BINARY, '-n', '-r', $script])), $output, $status);
        self::assertSame(0, $status, implode("\n", $output));
        $all = json_decode(implode('', $output), true, flags: JSON_THROW_ON_ERROR);
        self::assertIsArray($all);
        $declared = self::carried($all);
        self::assertNotSame([], $declared, 'the build carries a component');

        $registered = (new ReflectionExtension('lunarlight'))->getClassNames();
        sort($registered);
        $named = array_keys($declared);
        sort($named);
        self::assertSame($registered, $named, 'the stubs declare each class the extension registers, and no other');

        $of = require $declaration;
        self::assertInstanceOf(Closure::class, $of);
        // Every class that differs is told at once, as a run that stopped at the first hides the rest.
        [$wider, $stubs, $registers] = [[], [], []];
        foreach ($declared as $class => $stubbed) {
            self::assertIsArray($stubbed);
            [$stub, $declaration] = $stubbed;
            self::assertIsString($stub);
            $component = strtok($stub, '-');
            self::assertTrue(class_exists($class) || interface_exists($class), (string) $class);
            self::assertSame($component, $this->component($class), "{$class} is declared in {$component}'s stub");
            $extension = $of(new ReflectionClass($class));
            self::assertIsArray($declaration);
            self::assertIsArray($extension);
            array_push($wider, ...self::wider(
                $class,
                $declaration['types'] ?? null,
                $extension['types'] ?? null,
            ));
            unset($declaration['types'], $extension['types']);
            if ($declaration !== $extension) {
                [$stubs[$class], $registers[$class]] = [$declaration, $extension];
            }
        }
        self::assertSame([], $wider, 'these say a type the extension does not take or answer');
        self::assertSame($stubs, $registers);
    }

    /**
     * Each type of `stubbed`, what a stub says the methods of `class` take and answer, that none of
     * the extension's own for the same place lets through. A place either says no type of is left.
     *
     * @return list<string>
     */
    private static function wider(string $class, mixed $stubbed, mixed $own): array
    {
        self::assertIsArray($stubbed);
        self::assertIsArray($own);
        $wider = [];
        foreach ($stubbed as $method => $places) {
            self::assertIsArray($places);
            self::assertIsArray($own[$method] ?? null, "{$class}::{$method}()");
            foreach ($places as $place => $types) {
                $declared = $own[$method][$place] ?? null;
                self::assertIsArray($types);
                self::assertIsArray($declared, "{$class}::{$method}() {$place}");
                self::assertContainsOnlyString($declared);
                foreach ($declared === [] ? [] : $types as $type) {
                    self::assertIsString($type);
                    if (!self::within($class, $type, $declared)) {
                        $wider[] = "{$method}() {$place}: {$type}, not " . implode('|', $declared);
                    }
                }
            }
        }

        return $wider;
    }

    /**
     * Whether a value of `type` is one of a type of `declared`, in a method of `class`.
     *
     * @param array<mixed> $declared
     */
    private static function within(string $class, string $type, array $declared): bool
    {
        $type = $type === 'static' ? $class : $type;
        $named = class_exists($type) || interface_exists($type);
        foreach ($declared as $one) {
            self::assertIsString($one);
            $one = $one === 'static' ? $class : $one;
            if (strcasecmp($type, $one) === 0
                || $one === 'mixed'
                || ($one === 'object' && $named)
                || ($one === 'bool' && \in_array($type, ['true', 'false'], true))
                || ($one === 'iterable' && \in_array($type, ['array', 'Traversable'], true))
                || ($named && is_a($type, $one, true))) {
                return true;
            }
        }

        return false;
    }

    /** Each parameter of the extension is named in camelCase, as PHP names one, for a named argument. */
    public function testEachParameterIsNamedInCamelCase(): void
    {
        $snake = [];
        foreach ((new ReflectionExtension('lunarlight'))->getClassNames() as $class) {
            foreach ((new ReflectionClass($class))->getMethods() as $method) {
                foreach ($method->getParameters() as $parameter) {
                    if (preg_match('/^[a-z][a-zA-Z0-9]*$/', $parameter->getName()) !== 1) {
                        $snake[] = "{$class}::{$method->getName()}(\${$parameter->getName()})";
                    }
                }
            }
        }
        self::assertSame([], $snake);
    }

    /**
     * What the stubs declare that the build carries: each class of a stub of a component or a part
     * it registers, which implements an interface of a component it leaves out, and that interface's
     * methods, only where it carries that component too. A refusal's `kind()` is its own in every
     * build, so `Refusal` takes none of its methods away with it.
     *
     * @param array<mixed> $all
     *
     * @return array<mixed>
     */
    private static function carried(array $all): array
    {
        $carried = [];
        foreach ($all as $class => $stubbed) {
            self::assertIsArray($stubbed);
            [$stub, $declaration] = $stubbed;
            self::assertIsString($stub);
            self::assertIsArray($declaration);
            if (!self::registers($stub)) {
                continue;
            }
            self::assertIsArray($declaration['implements']);
            self::assertIsArray($declaration['methods']);
            foreach ($declaration['implements'] as $at => $interface) {
                self::assertIsString($interface);
                $of = $all[$interface] ?? null;
                if (!\is_array($of) || !\is_string($of[0]) || self::registers($of[0])) {
                    continue;
                }
                unset($declaration['implements'][$at]);
                if ($interface === Refusal::class) {
                    continue;
                }
                self::assertIsArray($of[1]);
                self::assertIsArray($of[1]['methods']);
                $declaration['methods'] = array_diff_key($declaration['methods'], $of[1]['methods']);
            }
            $declaration['implements'] = array_values($declaration['implements']);
            $carried[$class] = [$stub, $declaration];
        }

        return $carried;
    }

    /** Whether the build carries the component or the part of one that `stub` is named for. */
    private static function registers(string $stub): bool
    {
        $name = self::PARTS[$stub] ?? strtok($stub, '-');

        return \defined('LUNARLIGHT_' . strtoupper(str_replace('-', '_', (string) $name)) . '_VERSION');
    }

    /** The component a class of the extension is of, by its namespace, as its stub is named. */
    private function component(string $class): string
    {
        self::assertSame(1, preg_match('/^Lunarlight\\\\(\w+)\\\\/', $class, $match), $class);

        return strtolower($match[1]);
    }
}
