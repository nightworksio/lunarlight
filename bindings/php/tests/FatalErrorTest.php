<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Tests\Support\Alone;
use Lunarlight\Tests\Support\Worker;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * A fatal error of PHP's met below the extension, in a callable it calls or as it asks PHP for
 * memory: what the handler held is dropped, the error is said once, by PHP, nothing of the
 * application's runs after but what it registered for the request's end, and the process serves the
 * next request. A build with debug assertions carries a function of each kind of handler that
 * holds something while it calls what it is handed, one that asks for memory, and one that tells
 * how much of what they held was dropped.
 */
final class FatalErrorTest extends TestCase
{
    /** A fatal error, which PHP meets as it compiles: an interface's method is public. */
    private const string FATAL = 'eval("interface Unmade { private function unmade(); }");';

    /** What PHP says of it. */
    private const string SAID = 'Fatal error: Access type for interface method Unmade::unmade() must be public';

    /**
     * What runs at the request's end: it tells how much was dropped, and that a panic after the
     * error is a fault still.
     */
    private const string AT_END = 'register_shutdown_function(static function (): void {'
        . ' echo "|dropped ", Lunarlight\Native\Tests\dropped(), "|";'
        . ' try { Lunarlight\Native\Tests\panickedWhereExtPhpRsCatches(); }'
        . ' catch (Error $error) { echo $error->getMessage(); } });';

    /** What a fault says, the bridge's `Failure::FAULT_SAID`. */
    private const string FAULT = 'the library broke off where it panicked';

    /** @return array<string, array{string}> */
    public static function functions(): array
    {
        return [
            'its own handler' => ['Lunarlight\Native\Tests\called'],
            'where ext-php-rs catches it' => ['Lunarlight\Native\Tests\calledWhereExtPhpRsCatches'],
        ];
    }

    #[DataProvider('functions')]
    public function testWhatAHandlerHeldIsDroppedAndTheRequestEnds(string $function): void
    {
        $answered = self::ended("{$function}(static function (): void { " . self::FATAL . ' });');

        self::assertStringContainsString(self::SAID, $answered);
        self::assertStringEndsWith('|dropped 1|' . self::FAULT, $answered);
    }

    #[DataProvider('functions')]
    public function testEachHandlerOfACallWithinACallDropsWhatItHeld(string $function): void
    {
        $inner = 'Lunarlight\Native\Tests\calledWhereExtPhpRsCatches(static function (): void { '
            . self::FATAL . ' });';
        $answered = self::ended("{$function}(static function (): void { {$inner} });");

        self::assertStringContainsString(self::SAID, $answered);
        self::assertStringEndsWith('|dropped 2|' . self::FAULT, $answered);
    }

    #[DataProvider('functions')]
    public function testWhatACallableThrowsIsThrownAsItIs(string $function): void
    {
        [$answered, $written] = Alone::ran(
            "try { {$function}(static fn() => throw new RuntimeException('said')); }"
            . ' catch (RuntimeException $thrown) { echo $thrown->getMessage(); }'
            . ' echo " ", Lunarlight\Native\Tests\dropped();',
        );

        self::assertSame(['said 1', ''], [$answered, $written]);
    }

    public function testAnErrorMetInPhpsAllocatorDropsWhatAGuardHolds(): void
    {
        $answered = self::ended('ini_set("memory_limit", "8M"); Lunarlight\Native\Tests\pastMemory();');

        self::assertStringContainsString('Fatal error: Allowed memory size of 8388608 bytes exhausted', $answered);
        self::assertStringEndsWith('|dropped 1|' . self::FAULT, $answered);
    }

    /**
     * A build with the address sanitizer tells here, if anywhere, of an object the request before
     * freed: the randomizer whose engine met the error.
     */
    public function testTheProcessServesTheNextRequest(): void
    {
        $worker = Worker::started();
        $before = $worker->asked('/');
        $fatal = $worker->asked('/fatal');
        $after = $worker->asked('/');

        self::assertMatchesRegularExpression('/^v \d+$/', $before);
        self::assertStringContainsString('Access type for interface method Unmade::unmade()', $fatal);
        self::assertSame(1, substr_count($fatal, 'Fatal error'));
        self::assertSame($before, $after);
    }

    /** What a PHP of its own writes as it runs `$code`, which a fatal error ends, said once. */
    private static function ended(string $code): string
    {
        [$answered] = Alone::ran(self::AT_END . " {$code} echo 'went on';", Alone::FATAL);

        self::assertSame(1, substr_count($answered, 'Fatal error: '));
        self::assertStringNotContainsString('went on', $answered);

        return $answered;
    }
}
