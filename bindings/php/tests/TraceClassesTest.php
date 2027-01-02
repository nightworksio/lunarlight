<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Fiber;
use Lunarlight\Redact\Redactor;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Trace\Answer;
use Lunarlight\Trace\Endpoint;
use Lunarlight\Trace\Export;
use Lunarlight\Trace\ExportError;
use Lunarlight\Trace\Limits;
use Lunarlight\Trace\Logger;
use Lunarlight\Trace\Meter;
use Lunarlight\Trace\Scope;
use Lunarlight\Trace\SpanContext;
use Lunarlight\Trace\Tracer;
use Lunarlight\Trace\TraceState;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use stdClass;
use TypeError;
use ValueError;

/**
 * The extension's trace classes beyond what the vectors ask: the constants the crate's tables
 * hold, an endpoint and an export that show the collector's host alone however its address
 * carries a token, and a tracer, a meter and a logger that send through a callable.
 */
final class TraceClassesTest extends TestCase
{
    private const string TOKEN = 'hunter2-' . 'token';
    private const string URL = 'https://user:pass@collector.example:4318/v1/traces?token=' . self::TOKEN;
    private const string PARENT = '00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01';

    public function testTheConstantsAreTheCrates(): void
    {
        $tables = Tables::of('trace');
        self::assertSame($tables['TRACEPARENT'], SpanContext::TRACEPARENT);
        self::assertSame($tables['TRACESTATE'], SpanContext::TRACESTATE);
        self::assertSame($tables['MOST_MEMBERS'], TraceState::MOST_MEMBERS);
        self::assertSame($tables['MOST_ANSWER'], Export::MOST_ANSWER);
        self::assertSame($tables['OVERFLOW'], Meter::OVERFLOW);
        self::assertSame($tables['SERVICE'], Tracer::SERVICE);
        self::assertSame($tables['SCOPE'], Tracer::SCOPE);
        self::assertEquals($tables['DEFAULT_BOUNDS'], Meter::defaultBounds());
        self::assertEquals($tables['SECONDS_BOUNDS'], Meter::secondsBounds());
        $limits = new Limits();
        $read = [
            'attributes' => $limits->attributes,
            'batch' => $limits->batch,
            'bytes' => $limits->bytes,
            'records' => $limits->records,
            'series' => $limits->series,
            'value' => $limits->value,
            'wait_ms' => $limits->waitMs,
        ];
        self::assertSame($tables['LIMITS'], $read);
    }

    public function testATokenInTheAddressAppearsNowhereAnEndpointOrAnExportIsShown(): void
    {
        $endpoint = Endpoint::json(new Secret(self::URL))
            ->withHeader('authorization', new Secret('Bearer ' . self::TOKEN));
        self::assertSame('collector.example', $endpoint->host);
        self::assertSame('json', $endpoint->encoding);
        $tracer = new Tracer('notes', $endpoint, new Redactor());
        $span = $tracer->begin('work');
        self::assertNotNull($span);
        $span->end();
        $export = $tracer->take();
        self::assertNotNull($export);
        $held = [$endpoint, $export, $tracer, $span, $export->url(), ...array_merge(...$export->headers())];
        foreach ($held as $value) {
            foreach (self::shown($value) as $text) {
                // A span shows its random ids, and PHP the number of each
                // object, as in `#143186`. Their digits spell the port now
                // and then, so they are left out of what is read.
                $text = (string) preg_replace('/[0-9a-f]{16,}|#[0-9]+/', '', $text);
                foreach ([self::TOKEN, 'user', 'pass', '4318', '/v1/traces'] as $hidden) {
                    self::assertStringNotContainsString($hidden, $text);
                }
            }
        }
        self::assertStringContainsString('collector.example', print_r($endpoint, true));
        self::assertStringContainsString('collector.example', print_r($export, true));
        // The client alone reads the whole address and the headers.
        self::assertSame(self::URL, $export->url()->expose());
        $headers = array_map(
            static fn(array $header): array => [
                $header[0],
                $header[1] instanceof Secret ? $header[1]->expose() : $header[1],
            ],
            $export->headers(),
        );
        self::assertSame([['content-type', 'application/json'], ['authorization', 'Bearer ' . self::TOKEN]], $headers);
        self::assertSame('POST', $export->method);
        self::assertSame(65536, $export->most);
        self::assertSame(['traces', 1, 'collector.example'], [$export->signal, $export->records, $export->host]);
        self::assertSame(1, $tracer->settle($export, Answer::of(200, ['content-type' => 'application/json'], '{}')));
    }

    /** PHP's own client sends the export, and may be led elsewhere by its answer. */
    public function testAnExportHandsItsSecretsOverUnderTheirNamesAndBoundToTheirHosts(): void
    {
        $url = new Secret(self::URL, 'COLLECTOR_URL')->onlyTo(['collector.example']);
        $key = new Secret('Bearer ' . self::TOKEN, 'COLLECTOR_KEY')->onlyTo(['collector.example', 'cdn.example']);
        $tracer = new Tracer('notes', Endpoint::json($url)->withHeader('authorization', $key), new Redactor());
        $tracer->begin('work')?->end();
        $export = $tracer->take();
        self::assertNotNull($export);
        $sent = $export->headers()[1][1];
        self::assertInstanceOf(Secret::class, $sent);
        foreach ([[$url, $export->url()], [$key, $sent]] as [$given, $handed]) {
            self::assertSame($given->expose(), $handed->expose());
            self::assertNull($handed->misdirected('collector.example', true));
            $refused = $handed->misdirected('evil.example', true);
            self::assertSame($given->misdirected('evil.example', true)?->secret, $refused?->secret);
            self::assertSame('unlisted', $refused?->kind());
        }
        self::assertNull($sent->misdirected('cdn.example', true));
    }

    public function testAHeaderIsReadOrRefusedAndCarriedOn(): void
    {
        $received = SpanContext::received([['TraceParent', self::PARENT], 'tracestate' => ['a=1', 'b=2']]);
        self::assertNotNull($received);
        self::assertSame([['traceparent', self::PARENT], ['tracestate', 'a=1,b=2']], $received->carried());
        self::assertSame('a=1,b=2', (string) $received->state());
        self::assertTrue($received->remote);
        self::assertNull(SpanContext::received([]));
        $this->expectException(TypeError::class);
        SpanContext::received([['traceparent']]);
    }

    public function testASpanSaysWhatItIsUntilItEnds(): void
    {
        $clock = Stopped::at('2027-01-15T08:00:00Z');
        $tracer = new Tracer(
            'notes',
            Endpoint::protobuf(new Secret('https://collector.example/v1/traces')),
            new Redactor(),
            ['version' => '1'],
            new Limits(batch: 1),
            new Scope('mine', '1.0'),
            restarting: true,
        );
        self::assertNull($tracer->carriedOn(['traceparent' => self::PARENT]));
        $span = $tracer->begin('work', 'server', SpanContext::read(self::PARENT), clock: $clock);
        self::assertNotNull($span);
        self::assertTrue($span->isRecording());
        $span->name('renamed');
        $span->setAll(['int' => 1, 'bool' => true, 'double' => 0.5, 'nan' => NAN, 'up' => INF, 'down' => -INF]);
        $span->set('texts', ['a', 'b']);
        $span->setAll(['ints' => [1], 'none' => [], 'flags' => [true, false], 'doubles' => [1, 0.5, NAN]]);
        $flag = true;
        $span->setAll(['referenced' => &$flag]);
        $span->status('ok');
        self::assertSame('0af7651916cd43dd8448eb211c80319c', $span->context()->traceId);
        $span->end($clock);
        self::assertFalse($span->isRecording());
        self::assertTrue($tracer->due($clock));
        self::assertSame(1, $tracer->pending());
        $refusals = [
            static fn() => $span->set('x', [1, 'a']),
            static fn() => $span->set('x', [true, 0.5]),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn() => $span->set('x', ['a' => 1]),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn() => $span->set('x', [[1]]),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn() => $span->setAll(['x' => null]),
        ];
        foreach ($refusals as $refused) {
            try {
                $refused();
                self::fail('a value of no attribute is refused');
            } catch (TypeError) {
            }
        }
        $this->expectException(ValueError::class);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $span->status('broken');
    }

    public function testAFlushSendsABatchAtATimeAndStopsAtTheFirstThatFailed(): void
    {
        $tracer = new Tracer(
            'notes',
            Endpoint::json(new Secret('https://collector.example/v1/traces')),
            new Redactor(),
            limits: new Limits(batch: 2),
        );
        $end = static function () use ($tracer): void {
            foreach (['one', 'two', 'three'] as $name) {
                $tracer->begin($name)?->end();
            }
        };
        $end();
        $seen = [];
        self::assertSame(3, $tracer->flush(static function (Export $export) use (&$seen): Answer {
            $seen[] = $export->records;

            return Answer::of(200);
        }));
        self::assertSame([2, 1], $seen);
        $end();
        try {
            $tracer->flush(static fn(Export $export): Answer => Answer::unanswered('timed_out'));
            self::fail('what went unanswered is refused');
        } catch (ExportError $failed) {
            self::assertSame(
                ['unanswered', 2, true, null],
                [$failed->reason, $failed->records, $failed->mayPass, $failed->status],
            );
        }
        try {
            $tracer->flush(static fn(Export $export): never => throw new RuntimeException('given up'));
            self::fail('what the sender throws is thrown');
        } catch (RuntimeException $thrown) {
            self::assertSame('given up', $thrown->getMessage());
        }
        self::assertSame(3, $tracer->counts()['failed']);
        $logger = new Logger('notes', Endpoint::json(new Secret('https://collector.example/v1/logs')), new Redactor());
        $logger->emit('info', 'x');
        try {
            $logger->flush(static fn(Export $export): Answer => Answer::of(503));
            self::fail('a collector that refused is refused');
        } catch (ExportError $refused) {
            self::assertSame(['refused', 503, true], [$refused->reason, $refused->status, $refused->mayPass]);
            self::assertSame('trace.export.refused', $refused->said()['id'] ?? null);
            self::assertContains('trace.lost.logs', Said::ids($refused->said()));
        }
        $logger->emit('info', 'x');
        try {
            $logger->flush(static fn(Export $export): Answer => Answer::of(400));
            self::fail('a collector that refused what it was sent is refused');
        } catch (ExportError $refused) {
            self::assertSame(['refused', 400, false], [$refused->reason, $refused->status, $refused->mayPass]);
        }
        $this->expectException(TypeError::class);
        $logger->emit('info', 'y');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $logger->flush(static fn(Export $export): string => 'sent');
    }

    /** A sender that is let go of answers nothing, so what it was handed is in the count of what failed. */
    public function testWhatASenderLetGoOfWasHandedIsCountedAsFailed(): void
    {
        $tracer = new Tracer(
            'notes',
            Endpoint::json(new Secret('https://collector.example/v1/traces')),
            new Redactor(),
        );
        $tracer->begin('one')?->end();
        $meter = new Meter('notes', new Redactor(), 'cumulative');
        $meter->counter('requests')->add(1);
        $endpoint = Endpoint::json(new Secret('https://collector.example/v1/metrics'));
        $send = static function (Export $export): Answer {
            Fiber::suspend();

            return Answer::of(200);
        };
        foreach ([
            static fn(): int => $tracer->flush($send),
            static fn(): int => $meter->flush($endpoint, $send),
        ] as $flush) {
            $fiber = new Fiber($flush);
            $fiber->start();
            unset($fiber);
        }

        self::assertSame([1, 0], [$tracer->counts()['failed'], $tracer->counts()['sent']]);
        self::assertSame([1, 0], [$meter->counts()['failed'], $meter->counts()['sent']]);
    }

    public function testAMeterCountsMeasuresAndIsReadAsPrometheusDoes(): void
    {
        $clock = Stopped::at('2027-01-15T08:00:00Z');
        $meter = new Meter('notes', new Redactor(), 'cumulative', clock: $clock);
        self::assertSame('cumulative', $meter->temporality);
        $counter = $meter->counter('requests');
        $counter->add(2, ['route' => '/']);
        $meter->histogram('sizes', bounds: [2.0, NAN, 1.0])->record(1.5);
        self::assertSame(['requests', 'sizes'], [$counter->name, $meter->histogram('sizes')->name]);
        self::assertStringStartsWith(
            "# TYPE requests_total counter\nrequests_total{route=\"/\"} 2\n",
            $meter->prometheus($clock),
        );
        $endpoint = Endpoint::grpc(new Secret('https://collector.example:4317'), 'metrics');
        $sent = static fn(Export $export): Answer => Answer::of(200, ['grpc-status' => '0']);
        self::assertSame(2, $meter->flush($endpoint, $sent, $clock));
        self::assertSame(2, $meter->counts()['sent']);
        $this->expectException(ValueError::class);
        $counter->add(-1);
    }

    public function testWhatIsHandedWrongIsRefused(): void
    {
        foreach ([[5], ['traceparent' => 5]] as $headers) {
            try {
                SpanContext::received($headers);
                self::fail('a header that is no name and string is refused');
            } catch (TypeError) {
            }
        }
        try {
            new Limits(batch: 0);
            self::fail('a batch of none is refused');
        } catch (ValueError) {
        }
        $endpoint = Endpoint::json(new Secret('https://collector.example/v1/traces'));
        $tracer = new Tracer('notes', $endpoint, new Redactor());
        $this->expectException(TypeError::class);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $tracer->begin('x', random: new stdClass());
    }

    public function testALimitOfNoneIsTakenAndOneBelowNoneOrNoRecordsHeldIsRefused(): void
    {
        $none = new Limits(attributes: 0, value: 0, waitMs: 0, series: 0, bytes: 0);
        self::assertSame(
            [0, 0, 0, 0, 0],
            [$none->attributes, $none->value, $none->waitMs, $none->series, $none->bytes],
        );
        $refusals = [
            static fn(): Limits => new Limits(records: 0),
            static fn(): Limits => new Limits(batch: 0),
            static fn(): Limits => new Limits(records: -1),
            static fn(): Limits => new Limits(attributes: -1),
            static fn(): Limits => new Limits(value: -1),
            static fn(): Limits => new Limits(waitMs: -1),
            static fn(): Limits => new Limits(series: -1),
            static fn(): Limits => new Limits(bytes: -1),
        ];
        foreach ($refusals as $refused) {
            try {
                $refused();
                self::fail('a limit below none, or no records or batch held, is refused');
            } catch (ValueError) {
            }
        }
    }

    public function testAnAnswerNoClientGivesIsRefusedAndAGrpcStatusIsSaid(): void
    {
        $endpoint = Endpoint::json(new Secret('https://collector.example/v1/traces'));
        $tracer = new Tracer('notes', $endpoint, new Redactor());
        $tracer->begin('work')?->end();
        $export = $tracer->take();
        self::assertNotNull($export);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $lost = Answer::unanswered('lost');
        foreach ([Answer::of(65536), Answer::of(-1), $lost] as $answer) {
            try {
                $tracer->settle($export, $answer);
                self::fail('an answer no client gives is refused');
            } catch (ValueError) {
            }
        }
        $meter = new Meter('notes', new Redactor(), 'delta');
        $meter->counter('requests')->add(1);
        $endpoint = Endpoint::grpc(new Secret('https://collector.example:4317'), 'metrics');
        $unavailable = static fn(Export $export): Answer => Answer::of(200, ['grpc-status' => '14']);
        try {
            $meter->flush($endpoint, $unavailable);
            self::fail('a gRPC status other than OK is refused');
        } catch (ExportError $failed) {
            self::assertSame(['failed', 14], [$failed->kind(), $failed->status]);
        }
    }

    public function testAnInstantPastTheThirtyTwoBitsOfASecondIsToldWhole(): void
    {
        // 2200 is past the 2^32 seconds of 2106, so the high half of the second is read too.
        $clock = Stopped::at('2200-01-01T00:00:00Z');
        $endpoint = Endpoint::json(new Secret('https://collector.example/v1/traces'));
        $tracer = new Tracer('notes', $endpoint, new Redactor());
        $tracer->begin('work', clock: $clock)?->end($clock);
        $export = $tracer->take();
        self::assertNotNull($export);
        self::assertStringContainsString('"startTimeUnixNano":"7258118400000000000"', $export->body());
    }

    public function testAMeterOfATemporalityThereIsNotIsRefused(): void
    {
        $this->expectException(ValueError::class);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        new Meter('notes', new Redactor(), 'weekly');
    }

    /** @return array<string, array{string, Closure(): mixed}> */
    public static function unnamed(): array
    {
        $collector = static fn(): Secret => new Secret('https://collector.example/v1/traces');

        return [
            'a signal' => [
                'the signal is none of traces, metrics and logs',
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Endpoint::grpc(new Secret('https://collector.example'), 'profiles'),
            ],
            'a kind' => [
                'the kind is none of internal, server, client, producer and consumer',
                static fn(): mixed => new Tracer('notes', Endpoint::json($collector()), new Redactor())
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    ->begin('work', 'batch'),
            ],
            'a severity' => [
                'the severity is none of trace, debug, info, warn, error and fatal',
                static function () use ($collector): void {
                    $logger = new Logger('notes', Endpoint::json($collector()), new Redactor());
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    $logger->emit('loud', 'x');
                },
            ],
            'an address that is no text' => [
                'a secret held in a text is not UTF-8',
                static fn(): mixed => Endpoint::json(new Secret("https://collector.example/\xff")),
            ],
            'a header that is no text' => [
                'a secret held in a text is not UTF-8',
                static fn(): mixed => Endpoint::json($collector())->withHeader('authorization', new Secret("\xff")),
            ],
        ];
    }

    #[DataProvider('unnamed')]
    public function testANameThereIsNotIsRefusedWithTheOnesThereAre(string $message, Closure $call): void
    {
        $refused = Printing::thrown($call);
        self::assertSame([ValueError::class, $message], [$refused::class, $refused->getMessage()]);
    }

    public function testAResourceAndAScopeOfNoVersionAreWrittenWithWhatIsSent(): void
    {
        $clock = Stopped::at('2027-01-15T08:00:00Z');
        $scope = new Scope('mine');
        self::assertNull($scope->version);
        $resource = ['service.version' => '1.2.3'];
        $endpoint = Endpoint::json(new Secret('https://collector.example/v1/all'));
        $logger = new Logger('notes', $endpoint, new Redactor(), $resource, scope: $scope);
        $logger->emit('info', 'x', clock: $clock);
        $meter = new Meter('notes', new Redactor(), 'delta', $resource, scope: $scope, clock: $clock);
        $meter->counter('requests')->add(1);
        foreach ([$logger->take(), $meter->take($endpoint, $clock)] as $export) {
            self::assertNotNull($export);
            self::assertStringContainsString(
                '{"key":"service.version","value":{"stringValue":"1.2.3"}}',
                $export->body(),
            );
            self::assertStringContainsString('"scope":{"name":"mine"}', $export->body());
        }
    }

    public function testASpanTakesAListOfOneTypeAndEveryAttributeAtOnce(): void
    {
        $endpoint = Endpoint::json(new Secret('https://collector.example/v1/traces'));
        $tracer = new Tracer('notes', $endpoint, new Redactor());
        $span = $tracer->begin('work');
        self::assertNotNull($span);
        foreach ([[1, true], [true, 1], ['a', 1]] as $mixed) {
            $refused = Printing::thrown(static function () use ($span, $mixed): void {
                $span->set('mixed', $mixed);
            });
            self::assertInstanceOf(TypeError::class, $refused);
        }
        $span->setAll(['flags' => [true, false], 'names' => ['a', 'b']]);
        $span->end();
        $span->setAll(['late' => 1]);
        $body = $tracer->take()?->body() ?? '';
        self::assertStringContainsString('{"values":[{"boolValue":true},{"boolValue":false}]}', $body);
        self::assertStringContainsString('{"values":[{"stringValue":"a"},{"stringValue":"b"}]}', $body);
        self::assertStringNotContainsString('mixed', $body);
        self::assertStringNotContainsString('late', $body);
    }

    public function testALoggerHoldsWhatItIsToldUntilItIsSettled(): void
    {
        $clock = Stopped::at('2027-01-15T08:00:00Z');
        $scope = new Scope('mine', '1.0');
        self::assertSame(['mine', '1.0'], [$scope->name, $scope->version]);
        $logger = new Logger(
            'notes',
            Endpoint::json(new Secret('https://collector.example/v1/logs')),
            new Redactor(),
            scope: $scope,
        );
        $logger->emit('warn', 'password=hunter2', ['a' => 1], SpanContext::read(self::PARENT), $clock);
        self::assertSame(1, $logger->pending());
        self::assertFalse($logger->due($clock));
        $export = $logger->take();
        self::assertNotNull($export);
        self::assertStringNotContainsString('hunter2', $export->body());
        self::assertSame(1, $logger->settle($export, Answer::of(200)));
        self::assertSame(1, $logger->counts()['sent']);
        $meter = new Meter('notes', new Redactor(), 'delta');
        $endpoint = Endpoint::json(new Secret('https://collector.example/v1/metrics'));
        self::assertSame(0, $meter->flush($endpoint, static fn(Export $export): Answer => Answer::of(200)));
        $meter->counter('requests')->add(1);
        $taken = $meter->take($endpoint);
        self::assertNotNull($taken);
        self::assertSame(1, $meter->settle($taken, Answer::of(200)));
    }

    /**
     * `value` as each way of printing it shows it.
     *
     * @return list<string>
     */
    private static function shown(mixed $value): array
    {
        ob_start();
        var_dump($value);
        $dumped = (string) ob_get_clean();

        return [
            $dumped,
            print_r($value, true),
            var_export($value, true),
            (string) json_encode($value),
            print_r((array) $value, true),
            \is_string($value) ? $value : '',
        ];
    }
}
