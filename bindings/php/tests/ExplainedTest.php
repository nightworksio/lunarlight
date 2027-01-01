<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Lunarlight\Cassette;
use Lunarlight\Http\Method;
use Lunarlight\Http\Request;
use Lunarlight\Locale;
use Lunarlight\MessageFormat;
use Lunarlight\OpenId;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Redact;
use Lunarlight\Secret\Secret;
use Lunarlight\Statement;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Trace;
use Lunarlight\Webhook;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;
use Throwable;

/**
 * Each exception of an engine explains itself as its engine explains its own error, whether the
 * extension threw it or an application made it: what happened in the engine's words, under the code
 * it is handed, with its own message as the detail.
 */
final class ExplainedTest extends TestCase
{
    private const string EMPTY = '{"version":1,"exchanges":[]}';

    /** @return array<string, array{class-string, Closure(): mixed, string}> */
    public static function refused(): array
    {
        return [
            'a cassette that is not read' => [
                Cassette\ReadError::class,
                static fn(): mixed => new Cassette\Cassette('['),
                'The cassette could not be read.',
            ],
            'a replay that strayed' => [
                Cassette\Strayed::class,
                static function (): void {
                    $replay = new Cassette\Replay(new Cassette\Cassette(self::EMPTY));
                    Printing::thrown(static fn(): mixed => $replay->send(
                        new Request(Method::Get, 'https://api.example/a'),
                    ));
                    $replay->finish();
                },
                'What the test asked is not what the cassette holds.',
            ],
            'a message that is not read' => [
                MessageFormat\Unreadable::class,
                static fn(): mixed => MessageFormat\Message::parse('{$x'),
                'Something is wrong with the message.',
            ],
            'a header that is not read' => [
                MessageFormat\Unreadable::class,
                static fn(): mixed => MessageFormat\PluralForms::parse('nplurals=2'),
                'The Plural-Forms header of the catalog cannot be read.',
            ],
            'a message not read to be pseudo-localised' => [
                MessageFormat\Unreadable::class,
                static fn(): mixed => MessageFormat\Pseudo::preset('accented')->write('{$x'),
                'Something is wrong with the message.',
            ],
            'an expression with no value' => [
                MessageFormat\Unevaluable::class,
                static fn(): mixed => MessageFormat\PluralForms::parse('nplurals=2; plural=1/n;')->evaluate('0'),
                'The Plural-Forms expression has no value for a count.',
            ],
            'options past their bounds' => [
                MessageFormat\PseudoRefused::class,
                static fn(): mixed => new MessageFormat\Pseudo(true, 1000, '[', ']')->write('Pay'),
                'A message could not be written as a pseudo-localised one.',
            ],
            'a marker that cannot stand in' => [
                Redact\InvalidRule::class,
                static fn(): mixed => throw Redact\InvalidRule::markerKey(),
                'The key markers are drawn with is too short.',
            ],
            'a value of too many values' => [
                Redact\TooMany::class,
                static fn(): mixed => throw new Redact\TooMany(),
                'The value holds more values than a redactor reads.',
            ],
            'a traceparent' => [
                Trace\TraceparentError::class,
                static fn(): mixed => Trace\SpanContext::read('00'),
                'A traceparent could not be read.',
            ],
            'a tracestate' => [
                Trace\TraceStateError::class,
                static fn(): mixed => Trace\TraceState::read(['A=b']),
                'A tracestate could not be read.',
            ],
            'records a collector refused' => [
                Trace\ExportError::class,
                static function (): void {
                    $url = new Secret('https://collector.example/v1/logs');
                    $logger = new Trace\Logger('notes', Trace\Endpoint::json($url), new Redact\Redactor());
                    $logger->emit('info', 'x');
                    $logger->flush(static fn(Trace\Export $export): Trace\Answer => Trace\Answer::of(404));
                },
                'The collector did not take what was sent.',
            ],
        ];
    }

    /** @param class-string $class */
    #[DataProvider('refused')]
    public function testARefusalSaysWhatHappenedAsItsEngineDoes(string $class, Closure $call, string $what): void
    {
        $refused = Printing::thrown($call);
        self::assertSame($class, $refused::class);
        self::assertSame([$what, $refused->getMessage()], self::explained($refused));
    }

    /**
     * What an engine says in its own catalog, which its crate holds to its words: that it is said,
     * the same of one that was thrown and of one an application made.
     */
    public function testARefusalAnApplicationMakesIsExplainedAsOneThatIsThrown(): void
    {
        $thrown = Printing::thrown(static fn(): mixed => Locale\Tag::parse(str_repeat('a', 9)));
        self::assertInstanceOf(Locale\TagError::class, $thrown);
        $made = new Locale\TagError($thrown->reason, $thrown->subtag);
        self::assertSame(self::explained($thrown), self::explained($made));
        foreach (
            [
                new Webhook\Refused(Webhook\Reason::WrongSignature),
                Webhook\Refused::unkept($thrown),
                new Webhook\Unsigned(Webhook\UnsignedReason::NoId),
                new OpenId\Refused(OpenId\Reason::WrongSignature),
                Printing::thrown(static fn(): mixed => Statement\Reader::read('', new Statement\Options(2026))),
            ] as $refused
        ) {
            [$what, $detail] = self::explained($refused);
            self::assertNotSame('', $what);
            self::assertStringContainsString($refused->getMessage(), (string) $detail);
        }
    }

    /** What an exception said is asked for with nothing, and asked with something is refused. */
    public function testWhatWasSaidIsAskedForWithNothing(): void
    {
        $refused = new Webhook\Refused(Webhook\Reason::WrongSignature);
        self::assertSame(['webhook.refused.wrong_signature'], array_column([$refused->said()], 'id'));
        // Handed through reflection, as no call written out may hand it an argument.
        $said = new ReflectionMethod($refused, 'said');
        $asked = Printing::thrown(static fn(): mixed => $said->invoke($refused, 'en'));
        self::assertInstanceOf(ArgumentCountError::class, $asked);
    }

    /** A leak says neither which secret nor where, so it has no detail to give. */
    public function testALeakHasNoDetail(): void
    {
        self::assertSame(['The text still holds a known secret.', null], self::explained(new Redact\Leak()));
    }

    /** A leak in a recording is told by its places, and never by the credential. */
    public function testAScrubThatIsRefusedIsExplainedByItsPlaces(): void
    {
        $secret = 'not-a-real-' . 'one-of-this-test';
        $text = '{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://api.example/'
            . bin2hex($secret) . '","headers":[],"body":{"text":[]}},"failure":"broken"}]}';
        $scrub = new Cassette\Scrub()->knowing(new Secret($secret));
        $refused = Printing::thrown(static fn(): mixed => new Cassette\Cassette($text)->scrubbed($scrub));
        self::assertInstanceOf(Cassette\Refused::class, $refused);
        [$what, $detail] = self::explained($refused);
        self::assertSame('The recording would still hold a credential.', $what);
        self::assertSame(implode('; ', $refused->places), $detail);
        self::assertStringNotContainsString(bin2hex($secret), $detail);
    }

    /** @return array{string, ?string} what happened, and the detail */
    private static function explained(Throwable $refused): array
    {
        self::assertInstanceOf(Explain::class, $refused);
        $code = Code::declare('ACME-1', 422, 'Refused', 'Read what was refused.', 'https://acme.example/errors');
        $problem = $refused->explain($code);
        self::assertSame('ACME-1', $problem->code->code);

        return [$problem->what, $problem->detail()];
    }
}
