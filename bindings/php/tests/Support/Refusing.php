<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Closure;
use PHPUnit\Framework\Assert;
use ReflectionClass;
use Throwable;

/**
 * How the tests that no trace shows a credential read a refusal (AGENTS.md rule 3): its message,
 * its trace, and the arguments of the extension's frames in it. Each component's
 * `<Component>NoTraceShowsTest` hands its refusals here, as each `<Component>PrintsNothingTest`
 * hands what it makes to {@see Printing}.
 */
final class Refusing
{
    /**
     * That what `refused` throws, and each exception before it, shows nothing of `shown`, the part
     * of `secret` no refusal may show: in its message, its trace, or the arguments of a frame of
     * the extension's. An exception whose message is `secret` is the one the caller handed as the
     * one before, which is the caller's own.
     *
     * @param Closure(): mixed $refused
     */
    public static function showsNothing(Closure $refused, string $secret, string $shown): void
    {
        $thrown = self::tracesNothing($refused, $secret, $shown);
        for ($exception = $thrown; $exception !== null; $exception = $exception->getPrevious()) {
            if ($exception->getMessage() !== $secret) {
                Assert::assertStringNotContainsString($shown, $exception->getMessage());
            }
        }
    }

    /**
     * What `refused` throws, which shows nothing of `shown` in its trace or the arguments of a frame
     * of the extension's: {@see self::showsNothing()} but for the message, for a component whose
     * refusal quotes a part of what it read by decision, as ADR-0008 says of `locale`.
     *
     * @param Closure(): mixed $refused
     */
    public static function tracesNothing(Closure $refused, string $secret, string $shown): Throwable
    {
        // A trace keeps its frames' arguments as they were when it was thrown, so the setting is
        // put back before the trace is read. The failure of a call that is not refused is raised
        // outside the catch, where no `catch (Throwable)` can take it for a refusal.
        $previous = ini_set('zend.exception_ignore_args', '0');
        try {
            $thrown = Printing::thrown($refused);
        } finally {
            ini_set('zend.exception_ignore_args', (string) $previous);
        }
        for ($exception = $thrown; $exception !== null; $exception = $exception->getPrevious()) {
            if ($exception->getMessage() === $secret) {
                // The exception the caller handed as the one before, which is the caller's own.
                continue;
            }
            Assert::assertStringNotContainsString($shown, $exception->getTraceAsString());
            foreach ($exception->getTrace() as $frame) {
                if (self::ofTheExtension($frame['class'] ?? null)) {
                    Assert::assertStringNotContainsString($shown, print_r($frame['args'] ?? [], true));
                }
            }
        }

        return $thrown;
    }

    /**
     * Whether `class` is one the extension declares. The frames of the tests' own classes, this
     * one among them, are handed the credential by the test and share the `Lunarlight\` prefix,
     * so a frame is told by the extension that declares its class, not by its name.
     */
    private static function ofTheExtension(?string $class): bool
    {
        return $class !== null
            && class_exists($class)
            && new ReflectionClass($class)->getExtensionName() === 'lunarlight';
    }
}
