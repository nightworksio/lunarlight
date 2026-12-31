<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Closure;
use Exception;
use PHPUnit\Framework\Assert;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use Throwable;

/**
 * How the tests that nothing prints a credential print what they make: every way PHP has of
 * printing an object, and what a call throws.
 */
final class Printing
{
    /**
     * That no printing shows any of `held` of what `made` makes, which is of `class`, and that a
     * dump the class writes itself says something of it; or, where `made` is null, that every
     * public method of `class` is static, so that no object of it is made.
     *
     * @param (Closure(): object)|null $made
     */
    public static function showsNothing(string $class, ?Closure $made, string ...$held): void
    {
        if ($made === null) {
            Assert::assertTrue(class_exists($class), $class);
            $reflected = new ReflectionClass($class);
            foreach ($reflected->getMethods(ReflectionMethod::IS_PUBLIC) as $method) {
                Assert::assertTrue($method->isStatic() || $method->isConstructor(), "{$class}::{$method->name}");
            }

            return;
        }
        // An exception made here keeps no arguments in its trace, whose frames below its own are
        // PHPUnit's: the arguments of a refusal's own frames are read by the test of traces.
        $previous = ini_set('zend.exception_ignore_args', '1');
        try {
            $holder = $made();
        } finally {
            ini_set('zend.exception_ignore_args', (string) $previous);
        }
        Assert::assertSame($class, $holder::class);
        // An empty dump shows no credential either, and tells whoever reads it nothing.
        if (method_exists($holder, '__debugInfo')) {
            Assert::assertNotSame([], $holder->__debugInfo(), $class);
        }
        foreach (self::printed($holder) as $printer => $printed) {
            foreach ($held as $each) {
                Assert::assertStringNotContainsString($each, $printed, $printer);
            }
        }
    }

    /**
     * What each way PHP has of printing an object shows of `holder`, by its name: its printers,
     * a cast to an array, JSON, and the trace of a call it is handed to. Serialisation it refuses.
     *
     * @return array<string, string>
     */
    public static function printed(object $holder): array
    {
        $printed = [];
        foreach (['var_dump', 'print_r', 'var_export', 'debug_zval_dump'] as $printer) {
            ob_start();
            $printer($holder);
            $printed[$printer] = (string) ob_get_clean();
        }
        $printed['json_encode'] = (string) json_encode($holder);
        $printed['(array)'] = print_r((array) $holder, true);
        try {
            $printed['serialize'] = serialize($holder);
            Assert::fail($holder::class . ' was serialised');
        } catch (Exception $refused) {
            Assert::assertSame('Serialization of \'' . $holder::class . '\' is not allowed', $refused->getMessage());
        }
        $previous = ini_set('zend.exception_ignore_args', '0');
        try {
            $thrown = self::thrown(static fn(object $handed): never => throw new RuntimeException('handed'), $holder);
        } finally {
            ini_set('zend.exception_ignore_args', (string) $previous);
        }
        // The frame of the call it is handed to alone: the frames below it are the test's and
        // PHPUnit's own, and hand over the very texts the test holds.
        $frame = explode("\n", $thrown->getTraceAsString(), 2)[0];
        $printed['a trace'] = $frame . print_r($thrown->getTrace()[0]['args'] ?? [], true);

        return $printed;
    }

    /**
     * `object`, which a test makes sure is there.
     *
     * @template T of object
     *
     * @param ?T $object
     *
     * @return T
     */
    public static function present(?object $object): object
    {
        Assert::assertNotNull($object);

        return $object;
    }

    /** What `call` throws, given `arguments`. */
    public static function thrown(Closure $call, mixed ...$arguments): Throwable
    {
        try {
            $call(...$arguments);
        } catch (Throwable $thrown) {
            return $thrown;
        }
        Assert::fail('it was not refused');
    }
}
