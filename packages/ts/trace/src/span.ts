// A span: one piece of work of a trace, begun, told what it is, and ended, and the record it is
// kept as until it is sent.

import { inspectedAs } from '@nightworksio/lunarlight-secret';

import {
    type Attribute,
    type Scrub,
    type Value,
    Attribute as Made,
    scrubbedAll,
    scrubbedText,
    set,
} from './attribute.ts';
import type { SpanContext } from './context.ts';
import type { SpanId } from './id.ts';
import type { Limits } from './limits.ts';

/** What a span is to the work around it, as OTLP names it, without its `SPAN_KIND_`. */
export type Kind = 'internal' | 'server' | 'client' | 'producer' | 'consumer';

/** Every kind, in the order OTLP numbers them. */
export const KINDS: readonly Kind[] = Object.freeze([
    'internal',
    'server',
    'client',
    'producer',
    'consumer',
]);

/** The number OTLP writes `kind` as. */
export function kindNumber(kind: Kind): number {
    return KINDS.indexOf(kind) + 1;
}

/** What a status says of a span's work, by the name it has in every language. */
export type StatusCode = 'unset' | 'ok' | 'error';

/**
 * How a span's work went, as OTLP says it: nothing said, well, or failed for the reason written,
 * which is passed through the redactor as the span keeps it. It shows its code alone: an error's
 * words may be what a redactor has not seen yet.
 */
export class Status {
    /** Nothing is said of it: the work went as work of its kind goes. */
    static readonly UNSET: Status = new Status('unset', '');
    /** Whoever made the span says the work went well, whatever else did. */
    static readonly OK: Status = new Status('ok', '');

    /** What it says. */
    readonly code: StatusCode;
    readonly #words: string;

    private constructor(code: StatusCode, words: string) {
        this.code = code;
        this.#words = words;
    }

    /** The work failed, for the reason `words` say. */
    static error(words: string): Status {
        return new Status('error', words);
    }

    /** The words of an error, as they were told; none for any other status. */
    words(): string {
        return this.#words;
    }

    /** The number OTLP writes it as. */
    number(): number {
        return ['unset', 'ok', 'error'].indexOf(this.code);
    }

    /** The same status, its words passed through `scrub` and kept to `most` bytes. */
    scrubbed(scrub: Scrub, most: number): Status {
        return this.code === 'error' ? Status.error(scrubbedText(scrub, this.#words, most)) : this;
    }

    /** Its code. */
    toJSON(): string {
        return this.code;
    }

    /** Its code. */
    toString(): string {
        return this.code;
    }
}

inspectedAs(Status, 'Status', (status) => ({ code: status.code }));

/** What a span is told, before it passes through a redactor: what {@link SpanRecord.of} keeps. */
export interface SpanParts {
    /** What it is named. */
    readonly name: string;
    /** What it is to the work around it. */
    readonly kind: Kind;
    /** Where it stands in its trace. */
    readonly context: SpanContext;
    /** The span it is a child of, where it has one. */
    readonly parent?: SpanContext | undefined;
    /** When it began, in nanoseconds since the Unix epoch. */
    readonly start: bigint;
    /** When it ended, in nanoseconds since the Unix epoch. */
    readonly end: bigint;
    /** What it says of itself, each key once, its last value kept. */
    readonly attributes?: Iterable<readonly [string, Value]>;
    /** How its work went. */
    readonly status?: Status;
}

/**
 * A span as it is kept once it has ended, until it is sent: every text in it passed through the
 * redactor. A {@link Span} that ends is kept as one, and {@link SpanRecord.of} makes one of work
 * that was timed elsewhere, through a redactor alike. It shows its kind, its context and its
 * attributes' keys: what it says is the collector's to see.
 */
export class SpanRecord {
    /** What it is named. */
    name: string;
    /** What it is to the work around it. */
    readonly kind: Kind;
    /** Where it stands in its trace. */
    readonly context: SpanContext;
    /** Its parent's span, where it has one. */
    readonly parent: SpanId | undefined;
    /** Whether its parent is another service's, read from a request. */
    readonly parentIsRemote: boolean;
    /** When it began, in nanoseconds since the Unix epoch. */
    readonly start: bigint;
    /** When it ended, in nanoseconds since the Unix epoch. */
    end: bigint;
    /** What it says of itself, as the redactor left it. */
    readonly attributes: Attribute[];
    /** How many attributes were set past the most a span keeps. */
    dropped: number;
    /** How its work went. */
    status: Status;

    private constructor(
        name: string,
        kind: Kind,
        context: SpanContext,
        parent: SpanContext | undefined,
        start: bigint,
    ) {
        this.name = name;
        this.kind = kind;
        this.context = context;
        this.parent = parent?.spanId;
        this.parentIsRemote = parent?.remote ?? false;
        this.start = start;
        this.end = 0n;
        this.attributes = [];
        this.dropped = 0;
        this.status = Status.UNSET;
    }

    /**
     * The span `parts` tell, each text of it passed through `scrub` and kept to as much as `limits`
     * say, as a span that ends is kept.
     */
    static of(scrub: Scrub, limits: Limits, parts: SpanParts): SpanRecord {
        const most = limits.mostValue();
        const record = new SpanRecord(
            scrubbedText(scrub, parts.name, most),
            parts.kind,
            parts.context,
            parts.parent,
            parts.start,
        );
        const [attributes, dropped] = scrubbedAll(
            scrub,
            parts.attributes ?? [],
            limits.mostAttributes(),
            most,
        );
        record.attributes.push(...attributes);
        record.dropped = dropped;
        record.end = parts.end;
        record.status = (parts.status ?? Status.UNSET).scrubbed(scrub, most);
        return record;
    }

    /** A span begun at `start`, named `name` once it passed through the redactor. */
    static begun(
        name: string,
        kind: Kind,
        context: SpanContext,
        parent: SpanContext | undefined,
        start: bigint,
    ): SpanRecord {
        return new SpanRecord(name, kind, context, parent, start);
    }

    /** Its kind, its context and its attributes' keys. */
    toJSON(): object {
        return { kind: this.kind, context: this.context, attributes: this.attributes };
    }
}

inspectedAs(SpanRecord, 'SpanRecord', (record) => record.toJSON());

/** What a span asks of the tracer that began it. */
export interface Begun {
    /** The redactor every text passes through. */
    readonly scrub: Scrub;
    /** How much is kept. */
    readonly limits: Limits;
    /** The time now, in nanoseconds since the Unix epoch. */
    now(): bigint;
    /** Keeps `record` to be sent, where there is room for it, and counts it where there is none. */
    ended(record: SpanRecord): void;
}

/**
 * A span begun: one piece of work of a trace, which says what it is as it goes, and is kept to be
 * sent once it {@link Span.end | ends}.
 *
 * A span of a trace that is not sampled is begun all the same, so that the requests it sends on
 * carry its context, and keeps nothing. Every text it is told passes through the tracer's redactor
 * as it is told, so that what it keeps can leave the process; a span that is never ended is not
 * kept. It shows its context, and whether it keeps what it is told.
 */
export class Span {
    /** Where it stands in its trace: what a request it sends on carries, and what a span of its own work is begun under. */
    readonly context: SpanContext;
    readonly #tracer: Begun;
    #record: SpanRecord | undefined;

    /** The span `name` of `kind`, at `context`, a child of `parent` where it has one, begun now. */
    constructor(
        tracer: Begun,
        name: string,
        kind: Kind,
        context: SpanContext,
        parent: SpanContext | undefined,
    ) {
        this.#tracer = tracer;
        this.context = context;
        this.#record = context.sampled
            ? SpanRecord.begun(
                  scrubbedText(tracer.scrub, name, tracer.limits.mostValue()),
                  kind,
                  context,
                  parent,
                  tracer.now(),
              )
            : undefined;
    }

    /** Whether it keeps what it is told: whether its trace is sampled, and it has not ended. */
    isRecording(): boolean {
        return this.#record !== undefined;
    }

    /** Names it `name`, in place of the name it was begun with. */
    name(name: string): void {
        if (this.#record !== undefined) {
            this.#record.name = scrubbedText(
                this.#tracer.scrub,
                name,
                this.#tracer.limits.mostValue(),
            );
        }
    }

    /**
     * Sets the attribute `key` to `value`, in place of the value it held, passed through the
     * redactor first. One set past the most a span keeps is counted, and not kept.
     */
    set(key: string, value: Value): void {
        const record = this.#record;
        if (record === undefined) {
            return;
        }
        const limits = this.#tracer.limits;
        const attribute = Made.scrubbed(this.#tracer.scrub, key, value, limits.mostValue());
        record.dropped += set(record.attributes, attribute, limits.mostAttributes());
    }

    /**
     * Says how its work went. A status of {@link Status.OK} is final, as OTLP has it: it is set by
     * whoever knows best, and nothing said after it changes it. {@link Status.UNSET} changes
     * nothing.
     */
    status(status: Status): void {
        const record = this.#record;
        if (record === undefined || record.status.code === 'ok' || status.code === 'unset') {
            return;
        }
        record.status = status.scrubbed(this.#tracer.scrub, this.#tracer.limits.mostValue());
    }

    /**
     * Ends it now, and keeps it to be sent, where its trace is sampled and the tracer has room for
     * it; where it has none, it is counted as dropped. A span ends once: it keeps nothing after.
     */
    end(): void {
        const record = this.#record;
        if (record !== undefined) {
            this.#record = undefined;
            record.end = this.#tracer.now();
            this.#tracer.ended(record);
        }
    }

    /** Its context, and whether it keeps what it is told. */
    toJSON(): object {
        return { context: this.context, recording: this.isRecording() };
    }
}

inspectedAs(Span, 'Span', (span) => span.toJSON());
