<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Native\Trace\Answer;
use Lunarlight\Native\Trace\Endpoint;
use Lunarlight\Native\Trace\Export;
use Lunarlight\Native\Trace\Limits;
use Lunarlight\Native\Trace\Logger;
use Lunarlight\Native\Trace\Meter;
use Lunarlight\Native\Trace\Scope;
use Lunarlight\Native\Trace\Span;
use Lunarlight\Native\Trace\SpanContext;
use Lunarlight\Native\Trace\Tracer;
use Lunarlight\Native\Trace\TraceState;
use Lunarlight\Redact\Redactor;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Stopped;
use PHPUnit\Framework\TestCase;
use Random\Randomizer;
use TypeError;

/**
 * What each of the extension's trace classes answers, held to the value: every getter, every
 * count, what a dump shows, and each answer on both sides of what it decides, so that a method
 * that answered anything else would be told apart.
 */
final class TraceAnswersTest extends TestCase
{
    private const string PARENT = '00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01';
    private const string UNSAMPLED = '00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-00';
    private const string COLLECTOR = 'https://collector.example/v1/';

    public function testAContextSaysEachOfItsParts(): void
    {
        $read = SpanContext::read(self::PARENT);
        self::assertSame(
            ['0af7651916cd43dd8448eb211c80319c', 'b7ad6b7169203331', true, true],
            [$read->traceId, $read->spanId, $read->sampled, $read->remote],
        );
        self::assertSame(self::PARENT, $read->traceparent());
        self::assertSame([], $read->state()->members());
        self::assertSame([['traceparent', self::PARENT]], $read->carried());
        $unsampled = SpanContext::read(self::UNSAMPLED);
        self::assertSame([false, self::UNSAMPLED], [$unsampled->sampled, $unsampled->traceparent()]);
        $stated = $read->withState(TraceState::read(['a=1', 'b=2']));
        self::assertSame([['a', '1'], ['b', '2']], $stated->state()->members());
        self::assertSame('a=1,b=2', (string) $stated->state());
        self::assertSame(
            [['traceparent', self::PARENT], ['tracestate', 'a=1,b=2']],
            $stated->carried(),
        );
        $restated = $stated->withState(TraceState::read(['c=3']));
        self::assertSame([['c', '3']], $restated->state()->members());
        self::assertSame(
            [$read->traceId, $read->spanId, $read->sampled, $read->remote],
            [$restated->traceId, $restated->spanId, $restated->sampled, $restated->remote],
        );
        $received = SpanContext::received(['traceparent' => self::UNSAMPLED, 'tracestate' => 'k=v']);
        self::assertNotNull($received);
        self::assertSame([false, true, [['k', 'v']]], [
            $received->sampled,
            $received->remote,
            $received->state()->members(),
        ]);
        self::assertNull(SpanContext::received(['traceparent' => [self::PARENT, self::PARENT]]));
    }

    public function testASpanIsDrawnFromTheRandomizerAndSaysWhatItWasTold(): void
    {
        $clock = Stopped::at('2027-01-15T08:00:00Z');
        $tracer = self::tracer(new Limits(batch: 2));
        $root = $tracer->begin('root', 'server', random: self::drawn(0x11), clock: $clock);
        self::assertNotNull($root);
        $context = $root->context();
        self::assertSame(
            [str_repeat('11', 16), str_repeat('12', 8), true, false],
            [$context->traceId, $context->spanId, $context->sampled, $context->remote],
        );
        self::assertSame(
            ['traceId' => str_repeat('11', 16), 'spanId' => str_repeat('12', 8), 'recording' => 'true'],
            self::dumped($root),
        );
        $child = $tracer->begin('child', 'client', $context, self::drawn(0x21), $clock);
        self::assertNotNull($child);
        self::assertSame(
            [str_repeat('11', 16), str_repeat('21', 8)],
            [$child->context()->traceId, $child->context()->spanId],
        );
        $root->name('renamed');
        $root->set('size', 3);
        $root->setAll(['ratio' => 0.5, 'up' => true]);
        $root->status('error', 'broke');
        $root->end($clock);
        $child->status('unset');
        $child->end($clock);
        self::assertFalse($root->isRecording());
        self::assertSame('false', self::dumped($root)['recording']);
        $export = $tracer->take();
        self::assertNotNull($export);
        $body = $export->body();
        foreach (['"name":"renamed"', '"key":"size"', '"intValue":"3"', '"doubleValue":0.5', '"boolValue":true',
            '"message":"broke"', '"kind":3', '"parentSpanId":"' . str_repeat('12', 8) . '"'] as $said) {
            self::assertStringContainsString($said, $body);
        }
        // A randomizer left out, or `null`, is PHP's own.
        $own = $tracer->begin('own', random: null);
        self::assertNotNull($own);
        self::assertNotSame(str_repeat('11', 16), $own->context()->traceId);
    }

    public function testATracerCountsHoldsAndSettlesWhatItSent(): void
    {
        $clock = Stopped::at('2027-01-15T08:00:00Z');
        $tracer = self::tracer(new Limits(batch: 2));
        self::assertSame(0, $tracer->pending());
        self::assertFalse($tracer->due($clock));
        $none = $tracer->take();
        self::assertNull($none);
        foreach ([0x31, 0x41, 0x51] as $byte) {
            $tracer->begin('work', random: self::drawn($byte), clock: $clock)?->end($clock);
        }
        self::assertSame(3, $tracer->pending());
        self::assertTrue($tracer->due($clock));
        $counted = ['ended' => 3, 'dropped' => 0, 'undrawn' => 0, 'sent' => 0, 'rejected' => 0, 'failed' => 0];
        self::assertSame($counted, $tracer->counts());
        self::assertSame($counted, self::dumped($tracer));
        $export = $tracer->take();
        self::assertNotNull($export);
        self::assertSame(['traces', 2, 'collector.example', 'POST', 65536], [
            $export->signal,
            $export->records,
            $export->host,
            $export->method,
            $export->most,
        ]);
        self::assertSame(
            ['signal' => 'traces', 'records' => '2', 'host' => 'collector.example'],
            self::dumped($export),
        );
        $partial = Answer::of(200, ['content-type' => 'application/json'], '{"partialSuccess":{"rejectedSpans":"1"}}');
        self::assertSame(1, $tracer->settle($export, $partial));
        self::assertSame(['sent' => 1, 'rejected' => 1], array_intersect_key(
            $tracer->counts(),
            ['sent' => 0, 'rejected' => 0],
        ));
        self::assertSame(1, $tracer->flush(static fn(Export $export): Answer => Answer::of(200)));
        self::assertSame(0, $tracer->pending());
        $continuing = self::tracer(new Limits());
        $carried = $continuing->carriedOn(['traceparent' => self::PARENT]);
        self::assertNotNull($carried);
        self::assertSame([self::PARENT, true], [$carried->traceparent(), $carried->remote]);
        self::assertNull($continuing->carriedOn([]));
    }

    public function testASenderThatIsNoCallableIsATypeError(): void
    {
        $tracer = self::tracer(new Limits());
        $tracer->begin('work')?->end();

        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('a callable that sends an Export was expected');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $tracer->flush('no such sender');
    }

    public function testAnEndpointAndAnExportShowTheirHostAndSendTheirHeaders(): void
    {
        $json = Endpoint::json(new Secret(self::COLLECTOR . 'traces'));
        $protobuf = Endpoint::protobuf(new Secret('https://other.example/v1/traces'));
        $grpc = Endpoint::grpc(new Secret('https://grpc.example:4317'), 'logs');
        self::assertSame(
            [['json', 'collector.example'], ['protobuf', 'other.example'], ['grpc', 'grpc.example']],
            array_map(static fn(Endpoint $endpoint): array => [$endpoint->encoding, $endpoint->host], [
                $json,
                $protobuf,
                $grpc,
            ]),
        );
        self::assertSame(['encoding' => 'protobuf', 'host' => 'other.example'], self::dumped($protobuf));
        $keyed = $protobuf->withHeader('authorization', new Secret('Bearer key'));
        self::assertSame(['protobuf', 'other.example'], [$keyed->encoding, $keyed->host]);
        $logger = new Logger('notes', $keyed, new Redactor());
        $logger->emit('info', 'x');
        $export = $logger->take();
        self::assertNotNull($export);
        self::assertSame('https://other.example/v1/traces', $export->url()->expose());
        $headers = $export->headers();
        self::assertSame(['content-type', 'application/x-protobuf'], $headers[0]);
        self::assertSame('authorization', $headers[1][0]);
        self::assertInstanceOf(Secret::class, $headers[1][1]);
        self::assertSame('Bearer key', $headers[1][1]->expose());
        self::assertCount(2, $headers);
        $logs = new Logger('notes', $grpc, new Redactor());
        $logs->emit('info', 'x');
        $framed = $logs->take();
        self::assertNotNull($framed);
        self::assertSame(
            'https://grpc.example:4317/opentelemetry.proto.collector.logs.v1.LogsService/Export',
            $framed->url()->expose(),
        );
        self::assertSame("\0", substr($framed->body(), 0, 1));
    }

    public function testALoggerCountsHoldsAndSettlesWhatItSent(): void
    {
        $clock = Stopped::at('2027-01-15T08:00:00Z');
        $logger = new Logger(
            'notes',
            Endpoint::json(new Secret(self::COLLECTOR . 'logs')),
            new Redactor(),
            limits: new Limits(batch: 2),
        );
        self::assertSame(0, $logger->pending());
        self::assertFalse($logger->due($clock));
        $none = $logger->take();
        self::assertNull($none);
        foreach (['one', 'two', 'three'] as $body) {
            $logger->emit('info', $body, clock: $clock);
        }
        self::assertSame(3, $logger->pending());
        self::assertTrue($logger->due($clock));
        $counted = ['ended' => 3, 'dropped' => 0, 'undrawn' => 0, 'sent' => 0, 'rejected' => 0, 'failed' => 0];
        self::assertSame($counted, $logger->counts());
        self::assertSame($counted, self::dumped($logger));
        $export = $logger->take();
        self::assertNotNull($export);
        self::assertSame(['logs', 2], [$export->signal, $export->records]);
        self::assertSame(2, $logger->settle($export, Answer::of(200)));
        self::assertSame(1, $logger->flush(static fn(Export $export): Answer => Answer::of(200)));
        foreach (['four', 'five', 'six'] as $body) {
            $logger->emit('info', $body, clock: $clock);
        }
        $seen = [];
        self::assertSame(3, $logger->flush(static function (Export $export) use (&$seen): Answer {
            $seen[] = $export->records;

            return Answer::of(200);
        }));
        self::assertSame([2, 1], $seen);
    }

    public function testAMeterCountsWhatItSentAndShowsItsTemporality(): void
    {
        $clock = Stopped::at('2027-01-15T08:00:00Z');
        $meter = new Meter('notes', new Redactor(), 'delta', scope: new Scope('mine', '1'), clock: $clock);
        $endpoint = Endpoint::json(new Secret(self::COLLECTOR . 'metrics'));
        $none = $meter->take($endpoint, $clock);
        self::assertNull($none);
        $counter = $meter->counter('requests', 'how many', '{request}');
        $counter->add(2);
        $counter->add(3, ['route' => '/']);
        $meter->histogram('sizes', 'how big', 'By', [1.0, 2.0])->record(1.5);
        self::assertSame(
            "# HELP requests_total how many\n# TYPE requests_total counter\nrequests_total 2\n"
            . "requests_total{route=\"/\"} 3\n# HELP sizes how big\n# TYPE sizes histogram\n"
            . "sizes_bucket{le=\"1\"} 0\nsizes_bucket{le=\"2\"} 1\n"
            . "sizes_bucket{le=\"+Inf\"} 1\nsizes_sum 1.5\nsizes_count 1\n",
            $meter->prometheus($clock),
        );
        $export = $meter->take($endpoint, $clock);
        self::assertNotNull($export);
        self::assertSame(['metrics', 3], [$export->signal, $export->records]);
        $body = $export->body();
        foreach (['"description":"how many"', '"unit":"{request}"', '"description":"how big"', '"unit":"By"',
            '"scope":{"name":"mine","version":"1"}'] as $said) {
            self::assertStringContainsString($said, $body);
        }
        self::assertSame(3, $meter->settle($export, Answer::of(200)));
        $counter->add(1);
        self::assertSame(1, $meter->flush($endpoint, static fn(Export $export): Answer => Answer::of(200), $clock));
        $counted = ['ended' => 4, 'dropped' => 0, 'undrawn' => 0, 'sent' => 4, 'rejected' => 0, 'failed' => 0];
        self::assertSame($counted, $meter->counts());
        self::assertSame([...$counted, 'temporality' => 'delta'], self::dumped($meter));
        self::assertSame('delta', $meter->temporality);
    }

    public function testALimitSaysEachOfItsParts(): void
    {
        $limits = new Limits(records: 9, batch: 8, attributes: 7, value: 6, wait_ms: 5, series: 4, bytes: 3);
        self::assertSame(
            [9, 8, 7, 6, 5, 4, 3],
            [
                $limits->records,
                $limits->batch,
                $limits->attributes,
                $limits->value,
                $limits->waitMs,
                $limits->series,
                $limits->bytes,
            ],
        );
    }

    /** A tracer of the service `notes`, sent to the collector as JSON, kept to `limits`. */
    private static function tracer(Limits $limits): Tracer
    {
        $endpoint = Endpoint::json(new Secret(self::COLLECTOR . 'traces'));

        return new Tracer('notes', $endpoint, new Redactor(), limits: $limits);
    }

    /** A randomizer that hands a trace's id of `byte` and a span's of the byte after it. */
    private static function drawn(int $byte): Randomizer
    {
        return new Randomizer(new Handed(str_repeat(\chr($byte), 16) . str_repeat(\chr($byte + 1), 8)));
    }

    /**
     * What `var_dump()` shows of `value`, as the array its `__debugInfo()` answered.
     *
     * @return array<array-key, mixed>
     */
    private static function dumped(Endpoint|Export|Logger|Meter|Span|Tracer $value): array
    {
        $shown = $value->__debugInfo();
        self::assertIsArray($shown);

        return $shown;
    }
}
