// What begins spans and keeps them until they are sent: the host's clock and random bytes, the
// redactor every text passes through, and a queue of a bounded length.

import { HOST_RANDOM, type Random, utf8 } from '@nightworksio/lunarlight-shared';
import type { Clock } from '@nightworksio/lunarlight-clock';
import type { HttpError, HttpResponse, Send } from '@nightworksio/lunarlight-http';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { nanos } from './clock.ts';
import { type ReceivedHeader, SpanContext } from './context.ts';
import type { Counts, Export } from './export.ts';
import { SpanId, TraceId } from './id.ts';
import { jsonTraces } from './json.ts';
import type { Scrub } from './attribute.ts';
import type { Limits } from './limits.ts';
import type { Described } from './otlp.ts';
import { protoTraces } from './proto.ts';
import { type Queue, type Queued, summed, WEIGHTS, weightOf } from './queue.ts';
import { Sending } from './sending.ts';
import { type Kind, Span, type SpanRecord } from './span.ts';

/** A span is sent as OTLP sends traces. */
const SPANS: Queued<SpanRecord> = {
    signal: 'traces',
    endedAt: (record) => record.end,
    weight: (record) =>
        weightOf([record.name, record.status.words()], record.attributes) +
        summed(
            record.context.state.members(),
            ([key, value]) => WEIGHTS.item + key.length + value.length,
        ),
    written: (endpoint, resource, scope, records) =>
        endpoint.encoding === 'json'
            ? utf8(jsonTraces(resource, scope, records))
            : protoTraces(resource, scope, records),
};

/**
 * How a service traces its work, before it is given the host's clock and random bytes: its name,
 * the collector its spans are sent to, the redactor every text of a span passes through, and how
 * much is kept. It shows its service, its endpoint as it shows itself, its scope, its limits and
 * whether it carries a request's trace on.
 */
export class Tracing extends Sending {
    #continuing = true;

    /**
     * The same, beginning a trace of its own for every request, whatever `traceparent` it arrives
     * with: for a service that trusts none of its callers to say which trace it is a part of, or
     * whether it is sampled.
     */
    restarting(): this {
        this.#continuing = false;
        return this;
    }

    /**
     * The tracer, reading the time each span begins and ends from `clock` and drawing the ids of
     * traces and spans from `random`, the host's own where none is given.
     */
    start(clock: Clock, random: Random = HOST_RANDOM): Tracer {
        return new Tracer(clock, random, this.described(), this.#continuing, this.queue(SPANS));
    }

    /** Its service, its endpoint, its scope, its limits and whether it carries a request's trace on. */
    override toJSON(): object {
        return { ...super.toJSON(), continuing: this.#continuing };
    }
}

inspectedAs(Tracing, 'Tracing', (tracing) => tracing.toJSON());

/**
 * What begins a service's spans and keeps them, once they end, until they are sent to its collector
 * over OTLP.
 *
 * It sends nothing on its own. A span is kept in a queue of a bounded length; {@link Tracer.take}
 * writes what is held as the request that sends it, for whoever holds the client, and
 * {@link Tracer.settle} counts what its answer says came of it. {@link Tracer.flush} does both
 * through a sender, and {@link Tracer.due} says when that is worth doing: after a request, from a
 * timer, or as a Worker's event ends with `waitUntil`, as its host allows. It shows what came of its
 * spans so far, and how many it holds.
 */
export class Tracer {
    readonly scrub: Scrub;
    readonly limits: Limits;
    readonly #clock: Clock;
    readonly #random: Random;
    readonly #continuing: boolean;
    readonly #queue: Queue<SpanRecord>;

    /** The tracer {@link Tracing.start} starts. */
    constructor(
        clock: Clock,
        random: Random,
        described: Described,
        continuing: boolean,
        queue: Queue<SpanRecord>,
    ) {
        this.scrub = described.scrub;
        this.limits = described.limits;
        this.#clock = clock;
        this.#random = random;
        this.#continuing = continuing;
        this.#queue = queue;
    }

    /** The time now, in nanoseconds since the Unix epoch. */
    now(): bigint {
        return nanos(this.#clock);
    }

    /** Keeps `record` to be sent, where there is room for it, and counts it as dropped where there is none. */
    ended(record: SpanRecord): void {
        this.#queue.kept(record);
    }

    /**
     * A span named `name`, of `kind`, begun now: a child of `parent`, of its trace and sampled as it
     * is, or the first span of a trace of its own, sampled, where there is none. None where the host
     * gave no random bytes to draw its id from, which is counted.
     */
    begin(name: string, kind: Kind, parent?: SpanContext): Span | undefined {
        let context: SpanContext;
        try {
            context =
                parent === undefined
                    ? new SpanContext(TraceId.drawn(this.#random), SpanId.drawn(this.#random), true)
                    : new SpanContext(
                          parent.traceId,
                          SpanId.drawn(this.#random),
                          parent.sampled,
                          parent.state,
                      );
        } catch {
            this.#queue.undrawn();
            return undefined;
        }
        return new Span(this, name, kind, context, parent);
    }

    /**
     * The context of the trace a request carries on, which a span of its work is begun as a child
     * of: what its `headers` say, as {@link SpanContext.received} reads them, where the tracer
     * carries a request's trace on, and none where it is {@link Tracing.restarting | restarting}
     * every trace.
     */
    carriedOn(headers: Iterable<ReceivedHeader>): SpanContext | undefined {
        return this.#continuing ? SpanContext.received(headers) : undefined;
    }

    /** What came of every span so far. */
    counts(): Counts {
        return this.#queue.counts();
    }

    /** How many spans have ended and are held, not sent yet. */
    pending(): number {
        return this.#queue.pending();
    }

    /** Whether what is held is due to be sent: a whole batch of it, one that takes half of the bytes that may be held, or a span that has waited as long as the limits let it. */
    due(): boolean {
        return this.#queue.due(this.now());
    }

    /**
     * The oldest spans held, a batch of them at most, taken out and written as the request that
     * sends them to the collector, OTLP over HTTP in the encoding its endpoint takes; none where none
     * is held. What is taken is the caller's to send, and to hand back to {@link Tracer.settle} with
     * its answer, so that the tracer counts what came of it.
     */
    take(): Export | undefined {
        return this.#queue.take();
    }

    /**
     * Counts what `answer` says came of the `spans` spans an export sent, and gives how many the
     * collector took.
     *
     * @throws {@link ExportError} where the collector did not answer, or answered with a status
     *     other than a success; its spans are counted as failed, and are not sent again
     */
    settle(spans: number, answer: HttpResponse | HttpError): number {
        return this.#queue.settle(spans, answer);
    }

    /**
     * Sends what is held, a batch at a time, through `send`, until what was held as it was called is
     * sent, and gives how many spans the collector took. A send that throws anything but an
     * `HttpError` counts its spans as failed, as they are taken for good, and is thrown on.
     *
     * @throws {@link ExportError} as {@link Tracer.settle} says, at the first batch that failed;
     *     what is held after it is left for the next call
     */
    flush(send: Send): Promise<number> {
        return this.#queue.flush(send);
    }

    /** What came of its spans so far, and how many it holds. */
    toJSON(): object {
        return this.#queue.toJSON();
    }
}

inspectedAs(Tracer, 'Tracer', (tracer) => tracer.toJSON());
