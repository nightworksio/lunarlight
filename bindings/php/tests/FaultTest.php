<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Error;
use Lunarlight\Tests\Support\Alone;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * A panic of the extension, which none of its code makes on purpose, is the bridge's fault: an
 * `Error` whose message quotes nothing the panic said, as the C ABI and the TypeScript packages
 * answer it, and nothing of it is written to standard error. A build with debug assertions, the one
 * the suite loads, carries a function that panics with a credential in each kind of handler: one
 * the extension writes itself, and one ext-php-rs writes and catches a panic in, as it does for
 * every method of a class. A panic that is not the extension's, on a thread PHP runs no request on,
 * is told by the hook that was there before the extension's, as it would be without the extension;
 * one on that thread within the extension's own code is said in no words.
 */
final class FaultTest extends TestCase
{
    /** What a fault says, the bridge's `Failure::FAULT_SAID`. */
    private const string SAID = 'the library broke off where it panicked';

    /** What each function panics with, in two halves as the extension spells it. */
    private const string PANICKED_WITH = 'whsec_' . 'n0t-a-real-one-4u';

    /** What the thread `panickedOnAnotherThread` starts panics with. */
    private const string ELSEWHERE = 'a thread PHP runs no request on panicked';

    /** @return array<string, array{string}> */
    public static function functions(): array
    {
        return [
            'its own handler' => ['Lunarlight\Native\Tests\panicked'],
            'where ext-php-rs catches it' => ['Lunarlight\Native\Tests\panickedWhereExtPhpRsCatches'],
        ];
    }

    #[DataProvider('functions')]
    public function testAPanicIsAFaultThatQuotesNothing(string $function): void
    {
        self::assertIsCallable($function);
        try {
            $function();
            self::fail("{$function} answered");
        } catch (Error $error) {
            self::assertSame(Error::class, $error::class);
            self::assertSame(self::SAID, $error->getMessage());
            self::assertSame(0, $error->getCode());
            self::assertNull($error->getPrevious());
            self::assertStringNotContainsString(self::PANICKED_WITH, (string) $error);
        }
    }

    #[DataProvider('functions')]
    public function testAnErrorThrownAfterAFaultKeepsItsMessage(string $function): void
    {
        self::assertIsCallable($function);
        try {
            $function();
            self::fail("{$function} answered");
        } catch (Error $error) {
            self::assertSame(self::SAID, $error->getMessage());
        }
        $message = 'Rust panic: said by the application';
        try {
            throw new Error($message);
        } catch (Error $error) {
            self::assertSame($message, $error->getMessage());
        }
    }

    /** An application's own exception is no fault, whatever the extension recovered from before it. */
    public function testWhatIsThrownAfterAPanicTheExtensionRecoveredFromKeepsItsMessage(): void
    {
        [$answered] = Alone::ran(
            'echo Lunarlight\Native\Tests\panickedAndWentOn() ? "panicked, " : "";'
            . ' try { throw new RuntimeException("said by the application"); }'
            . ' catch (Throwable $thrown) { echo $thrown::class, ": ", $thrown->getMessage(); }',
        );

        self::assertSame('panicked, RuntimeException: said by the application', $answered);
    }

    #[DataProvider('functions')]
    public function testAPanicWritesNothingToStandardError(string $function): void
    {
        [$answered, $written] = Alone::ran(sprintf(
            'try { %s(); } catch (Error $error) { echo $error::class, ": ", $error->getMessage(); }',
            $function,
        ));
        self::assertSame(Error::class . ': ' . self::SAID, $answered);
        self::assertSame('', $written);
    }

    public function testAPanicNotTheExtensionsIsToldByTheHookBeforeIt(): void
    {
        [$answered, $written] = Alone::ran(
            'Lunarlight\Native\Tests\panickedOnAnotherThread(); echo "answered";',
        );
        self::assertSame('answered', $answered);
        self::assertStringContainsString(self::ELSEWHERE, $written);
        self::assertStringContainsString('panicked at', $written);
        // The thread panicked within the extension's own code first, which is said in no words.
        self::assertStringNotContainsString(self::PANICKED_WITH, $written);
        self::assertSame(1, substr_count($written, 'panicked at'));
    }

    public function testAPanicOfTheExtensionAfterOneNotItsIsStillSaidInNoWords(): void
    {
        [$answered, $written] = Alone::ran(
            'Lunarlight\Native\Tests\panickedOnAnotherThread();'
            . ' try { Lunarlight\Native\Tests\panickedWhereExtPhpRsCatches(); }'
            . ' catch (Error $error) { echo $error->getMessage(); }',
        );
        self::assertSame(self::SAID, $answered);
        self::assertStringContainsString(self::ELSEWHERE, $written);
        self::assertStringNotContainsString(self::PANICKED_WITH, $written);
    }
}
