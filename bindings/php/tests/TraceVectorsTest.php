<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Native\Trace\Answer;
use Lunarlight\Native\Trace\Endpoint;
use Lunarlight\Native\Trace\Export;
use Lunarlight\Native\Trace\Limits;
use Lunarlight\Native\Trace\Logger;
use Lunarlight\Native\Trace\Meter;
use Lunarlight\Native\Trace\SpanContext;
use Lunarlight\Native\Trace\TraceparentError;
use Lunarlight\Native\Trace\Tracer;
use Lunarlight\Native\Trace\TraceState;
use Lunarlight\Native\Trace\TraceStateError;
use Lunarlight\Redact\Redactor;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use Random\Engine;
use Random\Randomizer;
use RuntimeException;
use ValueError;

/**
 * Every vector under `vectors/trace/`, answered by the extension's classes as the crate's own
 * runner answers it, each text through a redactor of the rules that ship. A span's ids are drawn
 * from a randomizer that hands the ids the vector names, and each instant is told by a stopped
 * clock: every instant of the vectors is a whole millisecond.
 *
 * @phpstan-type Said string|int|float|bool|list<string>|list<int>|list<float>|list<bool>
 */
final class TraceVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'trace';

    /** The collector every export of a vector is sent to. */
    private const string COLLECTOR = 'https://collector.example/v1/';

    /** The case being answered, below `vectors/trace/`, which says what it is by its directories. */
    private string $case = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->case = substr($path, \strlen(Files::repository('vectors/trace')) + 1);
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        $kind = explode('/', $this->case)[0];
        try {
            return match ($kind) {
                'traceparent' => ['ok' => self::traceparent($input->text('traceparent'))],
                'tracestate' => ['ok' => self::tracestate($input->texts('tracestate'))],
                'context' => ['ok' => self::received($input->list('headers'))],
                'traces' => ['ok' => $this->traces($input)],
                'metrics' => ['ok' => $this->metrics($input)],
                'logs' => ['ok' => $this->logs($input)],
                'answers' => ['ok' => $this->answers($input)],
                'endpoint' => self::collector($input),
                default => throw new RuntimeException("{$this->case} is no kind of case trace answers"),
            };
        } catch (TraceparentError|TraceStateError $refused) {
            return ['error' => $refused->reason];
        }
    }

    /**
     * The host of a collector, or that a secret of it is bound elsewhere, which a `ValueError` says
     * in the engine's words.
     *
     * @return array<string, mixed>
     */
    private static function collector(Input $input): array
    {
        $url = self::held($input->text('url'), $input, 'url_bound');
        $key = self::held('Bearer tok-4f9a', $input, 'key_bound');
        $signal = match ($input->any('signal')) {
            null, 'logs' => 'logs',
            'traces' => 'traces',
            'metrics' => 'metrics',
            default => throw new RuntimeException('no such signal'),
        };
        try {
            $made = match ($input->text('encoding')) {
                'json' => Endpoint::json($url),
                'protobuf' => Endpoint::protobuf($url),
                'grpc' => Endpoint::grpc($url, $signal),
                default => throw new RuntimeException('no such encoding'),
            };

            return ['ok' => ['host' => $made->withHeader('authorization', $key)->host]];
        } catch (ValueError $refused) {
            self::assertStringStartsWith('a secret bound to hosts', $refused->getMessage());
            self::assertStringNotContainsString('tok-4f9a', $refused->getMessage());

            return ['error' => 'misdirected'];
        }
    }

    /** The secret `value`, under the name and bound to the hosts `name` of the case says, or bound to nothing. */
    private static function held(string $value, Input $input, string $name): Secret
    {
        if ($input->any($name) === null) {
            return new Secret($value);
        }
        $given = $input->object($name);
        $hosts = Bound::of($given->texts('hosts'));
        $bound = $given->any('plain') === true ? $hosts->overPlain() : $hosts;

        return (new Secret($value, $given->text('name')))->boundTo($bound);
    }

    /** @return array<string, mixed> */
    private static function traceparent(string $text): array
    {
        $read = SpanContext::read($text);

        return [
            'trace_id' => $read->traceId,
            'parent_id' => $read->spanId,
            'sampled' => $read->sampled,
            'written' => $read->traceparent(),
        ];
    }

    /**
     * @param list<string> $values
     * @return array<string, mixed>
     */
    private static function tracestate(array $values): array
    {
        $state = TraceState::read($values);

        return ['members' => $state->members(), 'written' => (string) $state];
    }

    /**
     * @param list<mixed> $headers
     * @return array<string, mixed>|null
     */
    private static function received(array $headers): ?array
    {
        $context = SpanContext::received($headers);

        return $context === null ? null : self::shown($context);
    }

    /** @return array<string, mixed> */
    private static function shown(SpanContext $context): array
    {
        return [
            'trace_id' => $context->traceId,
            'parent_id' => $context->spanId,
            'sampled' => $context->sampled,
            'tracestate' => $context->state()->members(),
        ];
    }

    private function traces(Input $input): mixed
    {
        $tracer = new Tracer(
            $input->text('service'),
            $this->endpoint(),
            new Redactor(),
            self::attributes($input, 'resource'),
            limits: $input->has('bytes') ? new Limits(bytes: $input->number('bytes')) : null,
        );
        $begun = [];
        foreach ($input->objects('spans') as $span) {
            $parent = $span->has('parent') && $span->any('parent') !== null ? $span->object('parent') : null;
            $above = null;
            if ($parent !== null) {
                $above = $parent->has('span') ? $begun[$parent->number('span')] : self::context($parent);
            }
            $traceId = $span->maybe('trace_id') ?? '';
            $drawn = ($above === null ? (string) hex2bin($traceId) : '') . (string) hex2bin($span->text('span_id'));
            $made = $tracer->begin(
                $span->text('name'),
                self::kind($span->text('kind')),
                $above,
                new Randomizer(new Handed(str_pad($drawn, 24, "\0"))),
                self::at($span->text('start')),
            );
            self::assertNotNull($made);
            // Each is said in turn, as a key said twice is told twice.
            self::attributes($span, 'attributes', $pairs);
            foreach ($pairs as [$key, $value]) {
                $made->set($key, $value);
            }
            if ($span->has('status')) {
                $status = $span->any('status');
                if ($status === 'ok') {
                    $made->status('ok');
                } elseif ($status !== null) {
                    $made->status('error', $span->object('status')->text('error'));
                }
            }
            $begun[] = $made->context();
            $made->end(self::at($span->text('end')));
        }

        return $this->written($tracer->take());
    }

    /** @return list<mixed> */
    private function metrics(Input $input): array
    {
        $series = $input->has('series') ? $input->number('series') : null;
        $meter = new Meter(
            $input->text('service'),
            new Redactor(),
            $input->text('temporality') === 'delta' ? 'delta' : 'cumulative',
            limits: $series === null ? null : new Limits(series: $series),
            clock: self::at($input->text('start')),
        );
        $kinds = [];
        foreach ($input->objects('instruments') as $instrument) {
            $name = $instrument->text('name');
            $kinds[$name] = $instrument->text('kind');
            $description = $instrument->maybe('description') ?? '';
            $unit = $instrument->maybe('unit') ?? '';
            if ($kinds[$name] === 'counter') {
                $meter->counter($name, $description, $unit);
            } else {
                $bounds = $instrument->has('bounds')
                    ? array_map(self::double(...), $instrument->list('bounds'))
                    : Meter::defaultBounds();
                $meter->histogram($name, $description, $unit, $bounds);
            }
        }
        $endpoint = $this->endpoint();
        $read = [];
        foreach ($input->objects('steps') as $step) {
            foreach ($step->objects('record') as $recorded) {
                $name = $recorded->text('instrument');
                $told = self::attributes($recorded, 'attributes');
                if ($kinds[$name] === 'counter') {
                    $meter->counter($name)->add($recorded->number('value'), $told);
                } else {
                    $meter->histogram($name)->record((float) $recorded->real('value'), $told);
                }
            }
            $at = self::at($step->text('time'));
            $read[] = str_contains($this->case, '/prometheus/')
                ? $meter->prometheus($at)
                : $this->written($meter->take($endpoint, $at));
        }

        return $read;
    }

    private function logs(Input $input): mixed
    {
        $logger = new Logger($input->text('service'), $this->endpoint(), new Redactor());
        foreach ($input->objects('records') as $record) {
            $told = $record->has('context') && $record->any('context') !== null
                ? self::context($record->object('context'))
                : null;
            $logger->emit(
                self::severity($record->text('severity')),
                $record->text('body'),
                self::attributes($record, 'attributes'),
                $told,
                self::at($record->text('time')),
            );
        }

        return $this->written($logger->take());
    }

    /**
     * How many of the records of an `answers/` case, taken in one export, the collector took of
     * those it answered its `body` of, in JSON.
     */
    private function answers(Input $input): int
    {
        $records = $input->number('records');
        $answer = Answer::of(200, [['content-type', 'application/json']], $input->text('body'));
        $endpoint = $this->endpoint();
        $redactor = new Redactor();
        $made = range(0, $records - 1);
        switch ($input->text('signal')) {
            case 'traces':
                $tracer = new Tracer('answered', $endpoint, $redactor);
                foreach ($made as $_) {
                    $tracer->begin('sent', random: new Randomizer(new Handed(str_repeat("\1", 24))))?->end();
                }
                $sent = $tracer->take();
                self::assertNotNull($sent);

                return $tracer->settle($sent, $answer);
            case 'metrics':
                $meter = new Meter('answered', $redactor, 'cumulative');
                $counter = $meter->counter('sent');
                foreach ($made as $record) {
                    $counter->add(1, ['record' => $record]);
                }
                $sent = $meter->take($endpoint);
                self::assertNotNull($sent);

                return $meter->settle($sent, $answer);
            default:
                $logger = new Logger('answered', $endpoint, $redactor);
                foreach ($made as $_) {
                    $logger->emit('info', 'sent');
                }
                $sent = $logger->take();
                self::assertNotNull($sent);

                return $logger->settle($sent, $answer);
        }
    }

    private function endpoint(): Endpoint
    {
        return str_contains($this->case, '/protobuf/')
            ? Endpoint::protobuf(new Secret(self::COLLECTOR))
            : Endpoint::json(new Secret(self::COLLECTOR));
    }

    private function written(?Export $sent): mixed
    {
        if ($sent === null) {
            return null;
        }

        return str_contains($this->case, '/protobuf/')
            ? bin2hex($sent->body())
            : json_decode($sent->body(), flags: JSON_THROW_ON_ERROR);
    }

    /** The context a vector names: a `traceparent`, and the `tracestate` beside it. */
    private static function context(Input $told): SpanContext
    {
        $state = $told->maybe('tracestate');

        return SpanContext::read($told->text('traceparent'))
            ->withState(TraceState::read($state === null ? [] : [$state]));
    }

    /**
     * The attributes of the list `name`, by their keys, and each in turn as `pairs`.
     *
     * @param list<array{string, Said}>|null $pairs
     * @param-out list<array{string, Said}> $pairs
     * @return array<string, Said>
     */
    private static function attributes(Input $input, string $name, ?array &$pairs = null): array
    {
        $pairs = [];
        $attributes = [];
        foreach ($input->objects($name) as $attribute) {
            $key = $attribute->text('key');
            $value = match (true) {
                $attribute->has('text') => $attribute->text('text'),
                $attribute->has('int') => $attribute->number('int'),
                $attribute->has('bool') => (bool) $attribute->any('bool'),
                $attribute->has('texts') => $attribute->texts('texts'),
                $attribute->has('ints') => array_map(
                    static fn(mixed $whole): int => \is_int($whole)
                        ? $whole
                        : throw new RuntimeException('a whole number is an int'),
                    $attribute->list('ints'),
                ),
                $attribute->has('bools') => array_map(
                    static fn(mixed $flag): bool => $flag === true,
                    $attribute->list('bools'),
                ),
                $attribute->has('doubles') => array_map(self::double(...), $attribute->list('doubles')),
                default => self::double($attribute->any('double')),
            };
            $pairs[] = [$key, $value];
            $attributes[$key] = $value;
        }

        return $attributes;
    }

    /** @return 'internal'|'server'|'client'|'producer'|'consumer' */
    private static function kind(string $kind): string
    {
        return match ($kind) {
            'internal', 'server', 'client', 'producer', 'consumer' => $kind,
            default => throw new RuntimeException("{$kind} is no kind of span"),
        };
    }

    /** @return 'trace'|'debug'|'info'|'warn'|'error'|'fatal' */
    private static function severity(string $severity): string
    {
        return match ($severity) {
            'trace', 'debug', 'info', 'warn', 'error', 'fatal' => $severity,
            default => throw new RuntimeException("{$severity} is no severity"),
        };
    }

    private static function double(mixed $written): float
    {
        return match ($written) {
            'NaN' => NAN,
            'Infinity' => INF,
            '-Infinity' => -INF,
            default => \is_int($written) || \is_float($written)
                ? (float) $written
                : throw new RuntimeException('a double is a number'),
        };
    }

    /** A clock stopped at `nanos`, the nanoseconds since the Unix epoch, a whole millisecond. */
    private static function at(string $nanos): Stopped
    {
        $millis = intdiv((int) $nanos, 1_000_000);
        $at = DateTimeImmutable::createFromFormat(
            'U.u',
            \sprintf('%d.%06d', intdiv($millis, 1000), ($millis % 1000) * 1000),
        );
        self::assertInstanceOf(DateTimeImmutable::class, $at);

        return new Stopped($at);
    }
}

/** A source of random bytes that hands the bytes it was given, eight at a time. */
final class Handed implements Engine
{
    public function __construct(private string $bytes)
    {
    }

    public function generate(): string
    {
        $next = substr($this->bytes, 0, 8);
        $this->bytes = substr($this->bytes, 8);

        return str_pad($next, 8, "\0");
    }
}
