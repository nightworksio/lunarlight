<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use BackedEnum;
use Closure;
use Lunarlight\Cassette;
use Lunarlight\Config;
use Lunarlight\Http\Method;
use Lunarlight\Http\Request;
use Lunarlight\Locale;
use Lunarlight\MessageFormat;
use Lunarlight\Native\Trace;
use Lunarlight\Problem\Refusal;
use Lunarlight\Redact;
use Lunarlight\Secret\Secret;
use Lunarlight\Statement;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Webhook;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionExtension;
use Throwable;

/**
 * Every refusal of the extension is a `Refusal`, whichever component threw it, so that one handler
 * matches on `kind()` for any of them, and a refusal that has a reason of its own holds it as
 * `$reason`, the same name `kind()` says.
 */
final class RefusalTest extends TestCase
{
    private const string EMPTY = '{"version":1,"exchanges":[]}';

    public function testEachThrowableTheExtensionRegistersIsARefusal(): void
    {
        $throwables = 0;
        foreach (new ReflectionExtension('lunarlight')->getClassNames() as $class) {
            $reflected = new ReflectionClass($class);
            if (!$reflected->implementsInterface(Throwable::class)) {
                continue;
            }
            ++$throwables;
            self::assertTrue($reflected->implementsInterface(Refusal::class), $class);
        }
        self::assertGreaterThan(80, $throwables);
    }

    /**
     * Each refusal, how one is made, and its kind where it has no `$reason` to say it.
     *
     * @return array<string, array{Closure(): mixed, ?string}>
     */
    public static function refusals(): array
    {
        $secret = 'not-a-real-' . 'one-of-this-test';
        $leaked = '{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://api.example/'
            . bin2hex($secret) . '","headers":[],"body":{"text":[]}},"failure":"broken"}]}';

        return [
            'a cassette that is not read' => [static fn(): mixed => new Cassette\Cassette('['), null],
            'a cassette that leaks' => [
                static fn(): mixed => new Cassette\Cassette($leaked)->scrubbed(
                    new Cassette\Scrub()->knowing(new Secret($secret)),
                ),
                null,
            ],
            'a replay that strayed' => [
                static function (): void {
                    $replay = new Cassette\Replay(new Cassette\Cassette(self::EMPTY));
                    Printing::thrown(static fn(): mixed => $replay->send(
                        new Request(Method::Get, 'https://api.example/a'),
                    ));
                    $replay->finish();
                },
                'strayed',
            ],
            'marks that are the same' => [static fn(): mixed => new Config\Regions('# app', '# app'), null],
            'a tag too long' => [static fn(): mixed => Locale\Tag::parse(str_repeat('a', 9)), null],
            'a message that is not read' => [
                static fn(): mixed => MessageFormat\Message::parse('Hello {$name'),
                'syntax_error',
            ],
            'an expression with no value' => [
                static fn(): mixed => MessageFormat\PluralForms::parse('nplurals=2; plural=1/n;')->evaluate('0'),
                null,
            ],
            'options past their bounds' => [
                static fn(): mixed => new MessageFormat\Pseudo(true, 1000, '[', ']')->write('Pay'),
                null,
            ],
            'a function that refuses' => [
                static fn(): never => throw new MessageFormat\FunctionError('bad_operand'),
                null,
            ],
            'a key too short' => [static fn(): never => throw Redact\InvalidRule::markerKey(), null],
            'a value of too many values' => [static fn(): never => throw new Redact\TooMany(), 'too_many'],
            'a leak' => [static fn(): never => throw new Redact\Leak(), 'leak'],
            'an empty statement' => [
                static fn(): mixed => Statement\Reader::read('', new Statement\Options(2026)),
                null,
            ],
            'a traceparent' => [static fn(): mixed => Trace\SpanContext::read('00'), null],
            'a tracestate' => [static fn(): mixed => Trace\TraceState::read(['A=b']), null],
            'records a collector refused' => [
                static function (): void {
                    $url = new Secret('https://collector.example/v1/logs');
                    $logger = new Trace\Logger('notes', Trace\Endpoint::json($url), new Redact\Redactor());
                    $logger->emit('info', 'x');
                    $logger->flush(static fn(Trace\Export $export): Trace\Answer => Trace\Answer::of(404));
                },
                null,
            ],
            'a delivery refused' => [
                static fn(): never => throw new Webhook\Refused(Webhook\Reason::WrongSignature),
                null,
            ],
            'a delivery not signed' => [
                static fn(): never => throw new Webhook\Unsigned(Webhook\UnsignedReason::NoId),
                null,
            ],
        ];
    }

    #[DataProvider('refusals')]
    public function testARefusalSaysItsKindAsItsReason(Closure $made, ?string $kind): void
    {
        $refused = Printing::thrown($made);
        self::assertInstanceOf(Refusal::class, $refused);
        if ($kind === null) {
            self::assertTrue(property_exists($refused, 'reason'), $refused::class);
            $reason = $refused->reason;
            $kind = $reason instanceof BackedEnum ? (string) $reason->value : $reason;
        }
        self::assertIsString($kind);
        self::assertMatchesRegularExpression('/^[a-z]+(_[a-z]+)*$/', $kind);
        self::assertSame($kind, $refused->kind());
    }
}
