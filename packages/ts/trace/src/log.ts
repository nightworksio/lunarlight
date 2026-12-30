// Log records that carry the trace and the span they were written in, so that a collector puts a
// request's lines beside its spans; each body and each attribute through a redactor, and kept in a
// queue of a bounded length until it is sent.

import type { Clock } from '@nightworksio/lunarlight-clock';
import type { HttpError, HttpResponse, Send } from '@nightworksio/lunarlight-http';
import { inspectedAs } from '@nightworksio/lunarlight-secret';
import { utf8 } from '@nightworksio/lunarlight-shared';

import { type Attribute, type Scrub, type Value, scrubbedAll, scrubbedText } from './attribute.ts';
import { nanos } from './clock.ts';
import type { SpanContext } from './context.ts';
import type { Counts, Export } from './export.ts';
import type { SpanId, TraceId } from './id.ts';
import { jsonLogs } from './json.ts';
import type { Limits } from './limits.ts';
import type { Described } from './otlp.ts';
import { protoLogs } from './proto.ts';
import { type Queue, type Queued, weightOf } from './queue.ts';
import { Sending } from './sending.ts';
import type { Severity } from './severity.ts';

/** What a log record is told, before it passes through a redactor: what {@link LogRecord.of} keeps. */
export interface LogParts {
    /** When it was written, in nanoseconds since the Unix epoch. */
    readonly time: bigint;
    /** How severe what it says is. */
    readonly severity: Severity;
    /** What it says. */
    readonly body: string;
    /** What it says beside, each key once, its last value kept. */
    readonly attributes?: Iterable<readonly [string, Value]>;
    /** The span it was written in, where it was written in one. */
    readonly context?: SpanContext | undefined;
}

/**
 * A log record as it is kept until it is sent: every text in it passed through the redactor. It
 * shows its severity and the trace it was written in: what it says is the collector's to see.
 */
export class LogRecord {
    /** When it was written, in nanoseconds since the Unix epoch. */
    readonly time: bigint;
    /** How severe what it says is. */
    readonly severity: Severity;
    /** What it says, as the redactor left it. */
    readonly body: string;
    /** What it says beside, as the redactor left it. */
    readonly attributes: readonly Attribute[];
    /** How many attributes were told past the most a record keeps. */
    readonly dropped: number;
    /** The trace it was written in, where it was written in a span. */
    readonly traceId: TraceId | undefined;
    /** The span it was written in, where it was written in one. */
    readonly spanId: SpanId | undefined;
    /** The flags of the trace it was written in, which say whether the trace is sampled; none where it was written in no span. */
    readonly flags: number;

    private constructor(parts: LogParts, body: string, attributes: Attribute[], dropped: number) {
        this.time = parts.time;
        this.severity = parts.severity;
        this.body = body;
        this.attributes = attributes;
        this.dropped = dropped;
        this.traceId = parts.context?.traceId;
        this.spanId = parts.context?.spanId;
        this.flags = parts.context?.flags() ?? 0;
    }

    /** The record `parts` tell, its body and each attribute passed through `scrub` and kept to as much as `limits` say. */
    static of(scrub: Scrub, limits: Limits, parts: LogParts): LogRecord {
        const most = limits.mostValue();
        const [attributes, dropped] = scrubbedAll(
            scrub,
            parts.attributes ?? [],
            limits.mostAttributes(),
            most,
        );
        return new LogRecord(parts, scrubbedText(scrub, parts.body, most), attributes, dropped);
    }

    /** Its severity and the trace and the span it was written in. */
    toJSON(): object {
        return { severity: this.severity, trace: this.traceId, span: this.spanId };
    }
}

inspectedAs(LogRecord, 'LogRecord', (record) => record.toJSON());

/** A record is sent as OTLP sends logs. */
const RECORDS: Queued<LogRecord> = {
    signal: 'logs',
    endedAt: (record) => record.time,
    weight: (record) => weightOf([record.body], record.attributes),
    written: (endpoint, resource, scope, records) =>
        endpoint.encoding === 'json'
            ? utf8(jsonLogs(resource, scope, records))
            : protoLogs(resource, scope, records),
};

/**
 * How a service logs, before it is given the host's clock: its name, the collector its records are
 * sent to, the redactor every text of a record passes through, and how much is kept.
 */
export class Logging extends Sending {
    /** The logger, reading the time each record is written at from `clock`: the host's. */
    start(clock: Clock): Logger {
        return new Logger(clock, this.described(), this.queue(RECORDS));
    }
}

inspectedAs(Logging, 'Logging', (logging) => logging.toJSON());

/**
 * What writes a service's log records and keeps them until they are sent to its collector over
 * OTLP. It sends nothing on its own, as a tracer does not: {@link Logger.flush} sends what is held
 * through a sender. It shows what came of its records so far, and how many it holds.
 */
export class Logger {
    readonly #clock: Clock;
    readonly #scrub: Scrub;
    readonly #limits: Limits;
    readonly #queue: Queue<LogRecord>;

    /** The logger {@link Logging.start} starts. */
    constructor(clock: Clock, described: Described, queue: Queue<LogRecord>) {
        this.#clock = clock;
        this.#scrub = described.scrub;
        this.#limits = described.limits;
        this.#queue = queue;
    }

    /**
     * Writes `body`, of `severity`, saying `attributes` beside it, in the span `context` stands for
     * where there is one, so that the record carries its trace and its span: each text passed
     * through the redactor, and the record kept to be sent where the logger has room for it and
     * counted as dropped where it has none.
     */
    emit(
        severity: Severity,
        body: string,
        attributes: Iterable<readonly [string, Value]> = [],
        context?: SpanContext,
    ): void {
        const parts = { time: nanos(this.#clock), severity, body, attributes, context };
        this.#queue.kept(LogRecord.of(this.#scrub, this.#limits, parts));
    }

    /** What came of every record so far. */
    counts(): Counts {
        return this.#queue.counts();
    }

    /** How many records are held, not sent yet. */
    pending(): number {
        return this.#queue.pending();
    }

    /** Whether what is held is due to be sent: a whole batch of it, one that takes half of the bytes that may be held, or a record that has waited as long as the limits let it. */
    due(): boolean {
        return this.#queue.due(nanos(this.#clock));
    }

    /** The oldest records held, a batch of them at most, taken out and written as the request that sends them; none where none is held. */
    take(): Export | undefined {
        return this.#queue.take();
    }

    /**
     * Counts what `answer` says came of the `records` records an export sent, and gives how many the
     * collector took.
     *
     * @throws {@link ExportError} where the collector did not answer, or answered with a status
     *     other than a success; its records are counted as failed, and are not sent again
     */
    settle(records: number, answer: HttpResponse | HttpError): number {
        return this.#queue.settle(records, answer);
    }

    /**
     * Sends what is held, a batch at a time, through `send`, until what was held as it was called is
     * sent, and gives how many records the collector took.
     *
     * @throws {@link ExportError} as {@link Logger.settle} says, at the first batch that failed
     */
    flush(send: Send): Promise<number> {
        return this.#queue.flush(send);
    }

    /** What came of its records so far, and how many it holds. */
    toJSON(): object {
        return this.#queue.toJSON();
    }
}

inspectedAs(Logger, 'Logger', (logger) => logger.toJSON());
