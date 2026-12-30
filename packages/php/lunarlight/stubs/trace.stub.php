<?php

// The classes ext-lunarlight registers for `trace`, as PHP declares them, for an analysis and for
// an editor: its classes under `Lunarlight\Native\Trace\`. A plain value is a `readonly` property,
// which the extension serves by a getter; what may hold a credential is behind a method. It is
// never loaded: the extension defines these classes. The extension's `tests/StubTest.php` holds
// each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Native\Trace {
    use Exception;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Redact\Redactor;
    use Lunarlight\Secret\Secret;
    use Random\Randomizer;
    use TypeError;
    use ValueError;

    /** A `traceparent` that cannot be read. Only the extension makes one. */
    final class TraceparentError extends Exception implements Explain, Refusal
    {
        /** @var 'malformed'|'forbidden_version'|'trailing'|'zero_trace_id'|'zero_parent_id' */
        public readonly string $reason;

        private function __construct()
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
        }

        /** This error, explained as the engine explains it, as the problem `code`. */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /** A `tracestate` that cannot be read. Only the extension makes one. */
    final class TraceStateError extends Exception implements Explain, Refusal
    {
        /** @var 'member'|'key'|'value'|'repeated'|'too_many' */
        public readonly string $reason;

        private function __construct()
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
        }

        /** This error, explained as the engine explains it, as the problem `code`. */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * Records a collector did not take. It never names the collector's address. Only the extension
     * makes one.
     */
    final class ExportError extends Exception implements Explain, Refusal
    {
        /** @var 'unanswered'|'refused'|'failed' */
        public readonly string $reason;

        /** How many records were lost. */
        public readonly int $records;

        /** Whether the next request may fare better. */
        public readonly bool $mayPass;

        /** The status the collector answered with, or nothing where it did not answer. */
        public readonly ?int $status;

        private function __construct()
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
        }

        /** This error, explained as the engine explains it, as the problem `code`. */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    final class TraceState
    {
        public const int MOST_MEMBERS = 32;

        /**
         * @param list<string> $values
         *
         * @throws TraceStateError
         */
        public static function read(array $values): self
        {
        }

        /** @return list<array{string, string}> */
        public function members(): array
        {
        }

        public function __toString(): string
        {
        }
    }

    final class SpanContext
    {
        public const string TRACEPARENT = 'traceparent';
        public const string TRACESTATE = 'tracestate';

        public readonly string $traceId;
        public readonly string $spanId;
        public readonly bool $sampled;
        public readonly bool $remote;

        /** @throws TraceparentError */
        public static function read(string $traceparent): self
        {
        }

        /**
         * @param array<array-key, mixed> $headers
         *
         * @throws TypeError
         */
        public static function received(array $headers): ?self
        {
        }

        public function withState(TraceState $state): self
        {
        }

        public function state(): TraceState
        {
        }

        public function traceparent(): string
        {
        }

        /** @return list<array{string, string}> */
        public function carried(): array
        {
        }
    }

    final class Limits
    {
        public readonly int $records;
        public readonly int $batch;
        public readonly int $attributes;
        public readonly int $value;
        public readonly int $waitMs;
        public readonly int $series;
        public readonly int $bytes;

        /** @throws ValueError */
        public function __construct(
            int $records = 2048,
            int $batch = 512,
            int $attributes = 128,
            int $value = 4096,
            int $wait_ms = 5000,
            int $series = 2000,
            int $bytes = 8388608,
        ) {
        }
    }

    final class Scope
    {
        public readonly string $name;
        public readonly ?string $version;

        public function __construct(string $name, ?string $version = null)
        {
        }
    }

    final class Endpoint
    {
        /** @var 'json'|'protobuf'|'grpc' */
        public readonly string $encoding;
        public readonly string $host;

        /** @throws ValueError */
        public static function json(Secret $url): self
        {
        }

        /** @throws ValueError */
        public static function protobuf(Secret $url): self
        {
        }

        /**
         * @param 'traces'|'metrics'|'logs' $signal
         *
         * @throws ValueError
         */
        public static function grpc(Secret $origin, string $signal): self
        {
        }

        /** @throws ValueError */
        public function withHeader(string $name, Secret $value): self
        {
        }

        /** @return list<array{string, string}> */
        public function __debugInfo(): array
        {
        }
    }

    final class Export
    {
        public const int MOST_ANSWER = 65536;

        /** @var 'traces'|'metrics'|'logs' */
        public readonly string $signal;
        public readonly int $records;
        public readonly string $host;
        public readonly string $method;
        public readonly ?int $most;

        public function url(): Secret
        {
        }

        /** @return list<array{string, string|Secret}> */
        public function headers(): array
        {
        }

        public function body(): string
        {
        }

        /** @return list<array{string, string}> */
        public function __debugInfo(): array
        {
        }
    }

    final class Answer
    {
        /**
         * @param array<array-key, mixed>|null $headers
         *
         * @throws TypeError
         */
        public static function of(int $status, ?array $headers = null, ?string $body = null): self
        {
        }

        /** @param 'unsendable'|'refused'|'unconnected'|'broken'|'timed_out' $kind */
        public static function unanswered(string $kind): self
        {
        }
    }

    final class Tracer
    {
        public const string SERVICE = 'service.name';
        public const string SCOPE = 'lunarlight-trace';

        /**
         * @param array<string, string|int|float|bool|list<string>|list<int>|list<float>|list<bool>>|null $resource
         *
         * @throws TypeError
         */
        public function __construct(
            string $service,
            Endpoint $endpoint,
            Redactor $redactor,
            ?array $resource = null,
            ?Limits $limits = null,
            ?Scope $scope = null,
            bool $restarting = false,
        ) {
        }

        /**
         * @param 'internal'|'server'|'client'|'producer'|'consumer' $kind
         *
         * @throws ValueError|TypeError
         */
        public function begin(
            string $name,
            string $kind = 'internal',
            ?SpanContext $parent = null,
            ?Randomizer $random = null,
            ?object $clock = null,
        ): ?Span {
        }

        /**
         * @param array<array-key, mixed> $headers
         *
         * @throws TypeError
         */
        public function carriedOn(array $headers): ?SpanContext
        {
        }

        /** @return array{ended: int, dropped: int, undrawn: int, sent: int, rejected: int, failed: int} */
        public function counts(): array
        {
        }

        public function pending(): int
        {
        }

        public function due(?object $clock = null): bool
        {
        }

        public function take(): ?Export
        {
        }

        /** @throws ExportError|ValueError */
        public function settle(Export $export, Answer $answer): int
        {
        }

        /**
         * @param callable(Export): Answer $send
         *
         * @throws ExportError
         */
        public function flush(callable $send): int
        {
        }

        /** @return array<string, int> */
        public function __debugInfo(): array
        {
        }
    }

    final class Span
    {
        public function context(): SpanContext
        {
        }

        public function isRecording(): bool
        {
        }

        public function name(string $name): void
        {
        }

        /**
         * @param string|int|float|bool|list<string>|list<int>|list<float>|list<bool> $value
         *
         * @throws TypeError
         */
        public function set(string $key, string|int|float|bool|array $value): void
        {
        }

        /**
         * @param array<string, string|int|float|bool|list<string>|list<int>|list<float>|list<bool>> $attributes
         *
         * @throws TypeError
         */
        public function setAll(array $attributes): void
        {
        }

        /**
         * @param 'unset'|'ok'|'error' $code
         *
         * @throws ValueError
         */
        public function status(string $code, ?string $words = null): void
        {
        }

        public function end(?object $clock = null): void
        {
        }

        /** @return list<array{string, string}> */
        public function __debugInfo(): array
        {
        }
    }

    final class Meter
    {
        public const string OVERFLOW = 'otel.metric.overflow';

        /** @var 'delta'|'cumulative' */
        public readonly string $temporality;

        /**
         * @param 'delta'|'cumulative' $temporality
         * @param array<string, string|int|float|bool|list<string>|list<int>|list<float>|list<bool>>|null $resource
         *
         * @throws ValueError|TypeError
         */
        public function __construct(
            string $service,
            Redactor $redactor,
            string $temporality,
            ?array $resource = null,
            ?Limits $limits = null,
            ?Scope $scope = null,
            ?object $clock = null,
        ) {
        }

        /** @return list<float> */
        public static function defaultBounds(): array
        {
        }

        /** @return list<float> */
        public static function secondsBounds(): array
        {
        }

        public function counter(string $name, ?string $description = null, ?string $unit = null): Counter
        {
        }

        /** @param list<float>|null $bounds */
        public function histogram(
            string $name,
            ?string $description = null,
            ?string $unit = null,
            ?array $bounds = null,
        ): Histogram {
        }

        public function take(Endpoint $endpoint, ?object $clock = null): ?Export
        {
        }

        /** @throws ExportError|ValueError */
        public function settle(Export $export, Answer $answer): int
        {
        }

        /**
         * @param callable(Export): Answer $send
         *
         * @throws ExportError
         */
        public function flush(Endpoint $endpoint, callable $send, ?object $clock = null): int
        {
        }

        /** @return array{ended: int, dropped: int, undrawn: int, sent: int, rejected: int, failed: int} */
        public function counts(): array
        {
        }

        public function prometheus(?object $clock = null): string
        {
        }

        /** @return array<string, int|string> */
        public function __debugInfo(): array
        {
        }
    }

    final class Counter
    {
        public readonly string $name;

        /**
         * @param array<string, string|int|float|bool|list<string>|list<int>|list<float>|list<bool>>|null $attributes
         *
         * @throws ValueError|TypeError
         */
        public function add(int $value, ?array $attributes = null): void
        {
        }
    }

    final class Histogram
    {
        public readonly string $name;

        /**
         * @param array<string, string|int|float|bool|list<string>|list<int>|list<float>|list<bool>>|null $attributes
         *
         * @throws TypeError
         */
        public function record(float $value, ?array $attributes = null): void
        {
        }
    }

    final class Logger
    {
        /**
         * @param array<string, string|int|float|bool|list<string>|list<int>|list<float>|list<bool>>|null $resource
         *
         * @throws TypeError
         */
        public function __construct(
            string $service,
            Endpoint $endpoint,
            Redactor $redactor,
            ?array $resource = null,
            ?Limits $limits = null,
            ?Scope $scope = null,
        ) {
        }

        /**
         * @param 'trace'|'debug'|'info'|'warn'|'error'|'fatal' $severity
         * @param array<string, string|int|float|bool|list<string>|list<int>|list<float>|list<bool>>|null $attributes
         *
         * @throws ValueError|TypeError
         */
        public function emit(
            string $severity,
            string $body,
            ?array $attributes = null,
            ?SpanContext $context = null,
            ?object $clock = null,
        ): void {
        }

        /** @return array{ended: int, dropped: int, undrawn: int, sent: int, rejected: int, failed: int} */
        public function counts(): array
        {
        }

        public function pending(): int
        {
        }

        public function due(?object $clock = null): bool
        {
        }

        public function take(): ?Export
        {
        }

        /** @throws ExportError|ValueError */
        public function settle(Export $export, Answer $answer): int
        {
        }

        /**
         * @param callable(Export): Answer $send
         *
         * @throws ExportError
         */
        public function flush(callable $send): int
        {
        }

        /** @return array<string, int> */
        public function __debugInfo(): array
        {
        }
    }
}
