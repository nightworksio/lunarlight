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
 * next request. An `exit` in such a callable, and a fiber let go of in one, end what they end and are
 * no exception the extension answers for. A build with debug assertions carries a function of each kind of handler that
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

    /** The code of the algorithm a provider's key is asked for. */
    private const string ALGORITHM = 'Lunarlight\Crypto\Algorithm::fromJws("EdDSA")';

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

    #[DataProvider('functions')]
    public function testACallablePastItsMemoryEndsTheRequest(string $function): void
    {
        $answered = self::ended(
            "ini_set('memory_limit', '8M'); {$function}(static function (): void {"
            . ' for ($held = [];;) { $held[] = str_repeat("x", 1000); } });',
        );

        self::assertStringContainsString('Fatal error: Allowed memory size of 8388608 bytes exhausted', $answered);
        self::assertStringEndsWith('|dropped 1|' . self::FAULT, $answered);
    }

    #[DataProvider('functions')]
    public function testAnExitInACallableEndsTheRequest(string $function): void
    {
        $code = " {$function}(static function (): void { exit(3); }); echo 'went on';";
        [$answered] = Alone::ran(self::AT_END . $code, 3);

        self::assertSame('|dropped 1|' . self::FAULT, $answered);
    }

    public function testAnExitIsNoExceptionALookupThrew(): void
    {
        [$answered] = Alone::ran(
            'try { ' . self::judged('static fn() => exit(3)') . ' } catch (Throwable) { echo "caught"; }'
            . ' echo "went on";',
            3,
        );

        self::assertSame('', $answered);
    }

    /** @return array<string, array{string}> */
    public static function asked(): array
    {
        $engine = 'new class implements Random\Engine { public function generate(): string { exit(3); } }';
        $seen = 'new class implements Lunarlight\Webhook\Seen {'
            . ' public function insert(string $id, DateTimeImmutable $until): bool { exit(3); }'
            . ' public function release(string $id): void {} }';

        return [
            'a generator' => [self::walked('exit(3);')],
            'a sender' => [self::keys() . '->key(static fn() => exit(3), ' . self::ALGORITHM . ', "one");'],
            'a store' => [
                'new Lunarlight\Webhook\Verifier(Lunarlight\Webhook\Vendor::Shopify, "key")->verify(['
                . ' "X-Shopify-Hmac-Sha256" => base64_encode(hash_hmac("sha256", "body", "key", true)),'
                . ' "X-Shopify-Webhook-Id" => "b54557e4"], "body")'
                . "->once({$seen}, new DateTimeImmutable('2026-01-01T00:00:00Z'));",
            ],
            'a randomizer' => [
                'new Lunarlight\Crypto\SharedKey("k")->seal(new Lunarlight\Crypto\Sealing("p"), "v",'
                . " new Random\Randomizer({$engine}));",
            ],
        ];
    }

    #[DataProvider('asked')]
    public function testAnExitIsNoExceptionWhatIsAskedThrew(string $code): void
    {
        [$answered] = Alone::ran(
            "try { {$code} } catch (Throwable \$thrown) { echo 'caught ', \$thrown->getMessage(); } echo 'went on';",
            3,
        );

        self::assertSame('', $answered);
    }

    /** A flush that an exit ends is in the counts the request's end reads. */
    public function testWhatASenderThatExitsWasHandedIsCountedAsFailed(): void
    {
        [$answered] = Alone::ran(
            '$tracer = new Lunarlight\Trace\Tracer("notes", Lunarlight\Trace\Endpoint::json('
            . 'new Lunarlight\Secret\Secret("https://collector.example/v1/traces")), new Lunarlight\Redact\Redactor());'
            . ' $tracer->begin("one")?->end();'
            . ' register_shutdown_function(static function () use ($tracer): void {'
            . ' echo $tracer->counts()["failed"]; });'
            . ' $tracer->flush(static fn() => exit(3)); echo "went on";',
            3,
        );

        self::assertSame('1', $answered);
    }

    /** An autoloader PHP asks for the class a callable names is code of the application's too. */
    #[DataProvider('functions')]
    public function testAnErrorInAnAutoloaderDropsWhatIsHeld(string $function): void
    {
        $answered = self::ended(self::autoloading(self::FATAL) . " {$function}('Missing::run');");

        self::assertStringContainsString(self::SAID, $answered);
        self::assertStringEndsWith('|dropped 1|' . self::FAULT, $answered);
    }

    /** What it was asked with is dropped too, which the sanitizer tells of (sanitized.sh). */
    #[DataProvider('asked')]
    public function testAnErrorInWhatIsAskedEndsTheRequest(string $code): void
    {
        self::assertStringContainsString(
            self::SAID,
            self::ended(str_replace('exit(3)', rtrim(self::FATAL, ';'), $code)),
        );
    }

    /** @return array<string, array{string, string, int, int}> what runs, is said, PHP exits with and is dropped */
    public static function destroyed(): array
    {
        return [
            'nothing' => ['', 'went on', 0, 2],
            'an exit' => ['exit(3);', '', 3, 1],
            'an error' => [self::FATAL, self::SAID, Alone::FATAL, 1],
        ];
    }

    /** What is called with an object may be the last to hold it, and PHP runs its destructor as it is let go of. */
    #[DataProvider('destroyed')]
    public function testTheDestructorOfAnArgumentRunsWithinTheCall(
        string $code,
        string $said,
        int $exit,
        int $dropped,
    ): void {
        $made = "static fn(): object => new class { public function __destruct() { {$code} } }";
        [$answered] = Alone::ran(
            self::AT_END . " Lunarlight\\Native\\Tests\\handedOver(static function (object \$made): void {}, {$made});"
            . ' echo "went on";',
            $exit,
        );

        self::assertSame($said === 'went on', str_contains($answered, 'went on'));
        self::assertStringContainsString($said, $answered);
        self::assertStringEndsWith("|dropped {$dropped}|" . self::FAULT, $answered);
    }

    public function testAnExitInAnAutoloaderEndsTheRequest(): void
    {
        $code = self::autoloading('exit(3);')
            . ' try { ' . self::keys() . "->key('Missing::run', " . self::ALGORITHM . ', "one"); }'
            . ' catch (Throwable) { echo "caught"; } echo "went on";';
        [$answered] = Alone::ran($code, 3);

        self::assertSame('', $answered);
    }

    public function testTheEndOfAFiberIsNoExceptionALookupThrew(): void
    {
        $judged = self::judged('static function (): array { Fiber::suspend(); return []; }');
        [$answered] = Alone::ran(
            '$fiber = new Fiber(static function (): void {'
            . " try { {$judged} } catch (Throwable) { echo 'caught '; } finally { echo 'finally '; }"
            . ' echo "went on "; }); $fiber->start(); unset($fiber); echo "end";',
        );

        self::assertSame('finally end', $answered);
    }

    public function testAnErrorMetInAHandlerItselfDropsWhatAGuardHolds(): void
    {
        $answered = self::ended('Lunarlight\Native\Tests\erred();');

        self::assertStringContainsString('met in a handler', $answered);
        self::assertStringEndsWith('|dropped 1|' . self::FAULT, $answered);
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

    /** The code that walks a generator of names, which runs `$code` after the first. */
    private static function walked(string $code): string
    {
        return "Lunarlight\\Named\\Nearest::to('max', (static function () { yield 'may'; {$code} })());";
    }

    /** The code of an autoloader that runs `$code`. */
    private static function autoloading(string $code): string
    {
        return "spl_autoload_register(static function (): void { {$code} });";
    }

    /** The code of a provider's keys, which a sender is asked for. */
    private static function keys(): string
    {
        $document = '{"issuer": "https://id.example", "jwks_uri": "https://id.example/keys"}';

        return 'new Lunarlight\OAuth\ProviderKeys(Lunarlight\OAuth\Metadata::read('
            . "new Lunarlight\Http\Response(200, null, '{$document}'), 'https://id.example'))";
    }

    /** The code that judges a dial whose name `$lookup` looks up. */
    private static function judged(string $lookup): string
    {
        return 'new Lunarlight\Egress\Policy()->dialing('
            . "Lunarlight\Socket\Dial::tls('hooks.out-there', 443), {$lookup});";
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
