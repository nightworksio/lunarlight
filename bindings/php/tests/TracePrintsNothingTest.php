<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Native\Trace;
use Lunarlight\Redact\Redactor;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Native\Trace\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class TracePrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** A span's context, read from a request. */
    private const string TRACEPARENT = '00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01';

    /**
     * Every class of `Lunarlight\Native\Trace\` the extension registers objects of, each made
     * holding a credential wherever it can hold one, with the text it holds that nothing may show;
     * or `null` for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            // An endpoint's address and its headers are secrets, and a dump of an endpoint or
            // an export shows the host alone; what a span, a logger and a meter are told passes
            // through the redactor, and is not shown at all
            Trace\TraceparentError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Trace\SpanContext::read(self::SECRET)),
                self::SHOWN,
            ],
            Trace\TraceStateError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Trace\TraceState::read(['a=' . self::SECRET . ',A=b']),
                ),
                self::SHOWN,
            ],
            Trace\ExportError::class => [
                static fn(): object => Printing::thrown(static function (): mixed {
                    $tracer = self::tracer();

                    return $tracer->settle(Printing::present($tracer->take()), Trace\Answer::of(500, [], self::SECRET));
                }),
                self::SHOWN,
            ],
            Trace\TraceState::class => [
                static fn(): object => Trace\TraceState::read(['a=' . self::SECRET]),
                self::SHOWN,
            ],
            Trace\SpanContext::class => [
                static fn(): object => Trace\SpanContext::read(self::TRACEPARENT)
                    ->withState(Trace\TraceState::read(['a=' . self::SECRET])),
                self::SHOWN,
            ],
            Trace\Limits::class => [static fn(): object => new Trace\Limits(), self::SHOWN],
            Trace\Scope::class => [static fn(): object => new Trace\Scope('notes', '1.0'), self::SHOWN],
            Trace\Endpoint::class => [static fn(): object => self::collector(), self::SHOWN],
            Trace\Export::class => [static fn(): object => Printing::present(self::tracer()->take()), self::SHOWN],
            Trace\Answer::class => [static fn(): object => Trace\Answer::of(200, [], self::SECRET), self::SHOWN],
            Trace\Tracer::class => [static fn(): object => self::tracer(), self::SHOWN],
            Trace\Span::class => [
                static function (): object {
                    $span = Printing::present(new Trace\Tracer('notes', self::collector(), new Redactor())->begin('x'));
                    $span->set('note', self::SECRET);
                    $span->status('error', self::SECRET);

                    return $span;
                },
                self::SHOWN,
            ],
            Trace\Meter::class => [static fn(): object => self::meter(), self::SHOWN],
            Trace\Counter::class => [static fn(): object => self::meter()->counter('requests'), self::SHOWN],
            Trace\Histogram::class => [static fn(): object => self::meter()->histogram('sizes'), self::SHOWN],
            Trace\Logger::class => [
                static function (): object {
                    $logger = new Trace\Logger('notes', self::collector(), new Redactor());
                    $logger->emit('info', self::SECRET, ['note' => self::SECRET]);

                    return $logger;
                },
                self::SHOWN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }

    /** A collector whose address and header hold {@see self::SECRET}. */
    private static function collector(): Trace\Endpoint
    {
        return Trace\Endpoint::json(new Secret('https://collector.example/v1/traces?token=' . self::SECRET))
            ->withHeader('authorization', new Secret('Bearer ' . self::SECRET));
    }

    /** A tracer holding a span it was told {@see self::SECRET} in. */
    private static function tracer(): Trace\Tracer
    {
        $tracer = new Trace\Tracer('notes', self::collector(), new Redactor(), ['note' => self::SECRET]);
        $span = Printing::present($tracer->begin(self::SECRET));
        $span->set('note', self::SECRET);
        $span->end();

        return $tracer;
    }

    /** A meter that counted under {@see self::SECRET}. */
    private static function meter(): Trace\Meter
    {
        $meter = new Trace\Meter('notes', new Redactor(), 'delta');
        $meter->counter('requests')->add(1, ['note' => self::SECRET]);

        return $meter;
    }
}
