// Counters and histograms: what a service counts and measures of its work, each point told by its
// attributes, each through a redactor, and read as OTLP's metrics with the temporality the service
// chose.
//
// A meter keeps every series it has been told of in memory, a counter's sum or a histogram's buckets
// for each set of attributes, up to the most its limits allow, past which a point is counted under
// the one set OpenTelemetry names for what overflowed: so a value a client chooses, such as a path,
// cannot grow a meter without bound.
//
// The temporality is chosen, never assumed. Cumulative points count from when the meter started, as
// Prometheus reads every counter; delta points count from the last time the meter was read, as a
// backend that sums them itself asks for. Prometheus text is cumulative whichever is chosen, as
// Prometheus reads nothing else.

import { MOST_I64, MOST_U64, byBytes, utf8 } from '@nightworksio/lunarlight-bytes';
import type { Clock } from '@nightworksio/lunarlight-clock';
import type { HttpError, HttpResponse, Send } from '@nightworksio/lunarlight-http';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { type Attribute, type Scrub, type Value, scrubbedAll } from './attribute.ts';
import { nanos } from './clock.ts';
import {
    type Counting,
    type Counts,
    type Endpoint,
    type Export,
    ExportError,
    noCounts,
    settleCounts,
    settled,
} from './export.ts';
import { jsonMetrics } from './json.ts';
import type { Limits } from './limits.ts';
import { Described, type Resource, type Scope } from './otlp.ts';
import { prometheusText } from './prometheus.ts';
import { protoMetrics } from './proto.ts';
import { answered } from './queue.ts';

/** The key of the attribute every point counted past the most sets of attributes a metric keeps is told by. */
export const OVERFLOW = 'otel.metric.overflow';

/** The bounds of a histogram's buckets that OpenTelemetry gives one that names none of its own. */
export const DEFAULT_BOUNDS: readonly number[] = Object.freeze([
    0, 5, 10, 25, 50, 75, 100, 250, 500, 750, 1000, 2500, 5000, 7500, 10000,
]);

/** The bounds, in seconds, that OpenTelemetry's semantic conventions give a histogram of how long a request took. */
export const SECONDS_BOUNDS: readonly number[] = Object.freeze([
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1, 2.5, 5, 7.5, 10,
]);

/** What a point of a metric counts from, as OTLP names it, without its `AGGREGATION_TEMPORALITY_`. */
export type Temporality = 'delta' | 'cumulative';

/** Every temporality, in the order OTLP numbers them. */
export const TEMPORALITIES: readonly Temporality[] = Object.freeze(['delta', 'cumulative']);

/** The number OTLP writes `temporality` as. */
export function temporalityNumber(temporality: Temporality): number {
    return TEMPORALITIES.indexOf(temporality) + 1;
}

/** The value of a point of a sum: a whole number, as a counter counts, or a double. */
export type PointValue =
    | { readonly kind: 'int'; readonly value: bigint }
    | { readonly kind: 'double'; readonly value: number };

/** A point of a sum: its attributes, through a redactor, the time it counts from and the time it was read, and its value. */
export interface NumberPoint {
    readonly attributes: readonly Attribute[];
    /** When it counts from, in nanoseconds since the Unix epoch. */
    readonly start: bigint;
    /** When it was read, in nanoseconds since the Unix epoch. */
    readonly time: bigint;
    readonly value: PointValue;
}

/** What a histogram counted of one set of attributes: how many values, their sum, the least and the most of them, and how many fell in each bucket. */
export interface Counted {
    readonly count: bigint;
    readonly sum: number;
    readonly min: number | undefined;
    readonly max: number | undefined;
    /** How many fell in each bucket, one more than there are bounds. */
    readonly buckets: readonly bigint[];
}

/** A point of a histogram: its attributes, through a redactor, the times it counts from and was read at, its buckets' bounds and what it counted. */
export interface HistogramPoint {
    readonly attributes: readonly Attribute[];
    readonly start: bigint;
    readonly time: bigint;
    /** The most of each bucket but the last, in rising order. */
    readonly bounds: readonly number[];
    readonly counted: Counted;
}

/** What a metric's points are: a sum, as a counter keeps one, or a histogram. */
export type Data =
    | {
          readonly kind: 'sum';
          readonly temporality: Temporality;
          /** Whether it only ever grows, as a counter's does. */
          readonly monotonic: boolean;
          readonly points: readonly NumberPoint[];
      }
    | {
          readonly kind: 'histogram';
          readonly temporality: Temporality;
          readonly points: readonly HistogramPoint[];
      };

/** A metric as it is read: its name, what it is and the unit it counts in, as UCUM writes it (`s`, `By`, `{request}`), and its points. */
export interface Metric {
    readonly name: string;
    readonly description: string;
    readonly unit: string;
    readonly data: Data;
}

/**
 * The point of `value` that counts from `start` and was read at `time`, told by `attributes`, each
 * passed through `scrub` and kept to as much as `limits` say.
 */
export function numberPoint(
    scrub: Scrub,
    limits: Limits,
    attributes: Iterable<readonly [string, Value]>,
    start: bigint,
    time: bigint,
    value: PointValue,
): NumberPoint {
    const [kept] = scrubbedAll(scrub, attributes, limits.mostAttributes(), limits.mostValue());
    return { attributes: kept, start, time, value };
}

/**
 * The point of what `counted` holds in buckets of `bounds`, which counts from `start` and was read
 * at `time`, told by `attributes`, each passed through `scrub` and kept to as much as `limits` say.
 * Buckets are added or left out, as they hold nothing, so that there is one more than there are
 * bounds.
 */
export function histogramPoint(
    scrub: Scrub,
    limits: Limits,
    attributes: Iterable<readonly [string, Value]>,
    start: bigint,
    time: bigint,
    bounds: readonly number[],
    counted: Counted,
): HistogramPoint {
    const [kept] = scrubbedAll(scrub, attributes, limits.mostAttributes(), limits.mostValue());
    const buckets = Array.from({ length: bounds.length + 1 }, (_, at) => counted.buckets[at] ?? 0n);
    return { attributes: kept, start, time, bounds, counted: { ...counted, buckets } };
}

/** How many points `metric` holds. */
export function pointsOf(metric: Metric): number {
    return metric.data.points.length;
}

/** What a histogram is counting of one set of attributes. */
interface Tally {
    count: bigint;
    sum: number;
    min: number | undefined;
    max: number | undefined;
    buckets: bigint[];
}

/** Nothing counted, in a bucket for each of `bounds` and one past them. */
function none(bounds: readonly number[]): Tally {
    return {
        count: 0n,
        sum: 0,
        min: undefined,
        max: undefined,
        buckets: bounds.map(() => 0n).concat(0n),
    };
}

/** Counts `value` in `counted`, in the first bucket whose bound it is at most, as OpenTelemetry has a bound be the most of its bucket. */
function count(counted: Tally, bounds: readonly number[], value: number): void {
    const bucket = bounds.findIndex((bound) => !(bound < value));
    const at = bucket < 0 ? bounds.length : bucket;
    counted.buckets = counted.buckets.map((held, place) => (place === at ? held + 1n : held));
    counted.count = saturated(counted.count + 1n);
    counted.sum += value;
    counted.min = counted.min === undefined ? value : Math.min(counted.min, value);
    counted.max = counted.max === undefined ? value : Math.max(counted.max, value);
}

/** A copy of `counted`, which goes on counting apart from it. */
function copied(counted: Tally): Tally {
    return { ...counted, buckets: [...counted.buckets] };
}

/** What an instrument holds of one set of attributes: everything since the meter started, and what came since it was last read. */
interface Series<T> {
    readonly attributes: readonly Attribute[];
    whole: T;
    since: T | undefined;
}

/** An instrument: what it is, and what it holds of each set of attributes. */
type Instrument = {
    readonly name: string;
    readonly description: string;
    readonly unit: string;
} & (
    | { readonly kind: 'counter'; readonly series: Series<bigint>[] }
    | {
          readonly kind: 'histogram';
          readonly bounds: readonly number[];
          readonly series: Series<Tally>[];
      }
);

/**
 * What a service's metrics are, what they count from, and how much is kept, before it is given the
 * host's clock. It shows its service, its temporality, its scope and its limits.
 */
export class Metering {
    readonly #temporality: Temporality;
    readonly #described: Described;

    /**
     * The metering of the service `service`, whose every point's attributes pass through `scrub`
     * first, and whose points count as `temporality` says: chosen, as OTLP leaves it to the backend,
     * and a backend reads one alone. Every metric is written under this package's scope, and every
     * limit is the default.
     */
    constructor(service: string, scrub: Scrub, temporality: Temporality) {
        this.#temporality = temporality;
        this.#described = new Described(service, scrub);
    }

    /** The same, saying `key` of `value` of the service in every export. The value passes through the redactor as a point's attribute does. */
    resource(key: string, value: Value): this {
        this.#described.told(key, value);
        return this;
    }

    /** The same, keeping as much as `limits` say. */
    limits(limits: Limits): this {
        this.#described.limits = limits;
        return this;
    }

    /** The same, writing every metric under `scope`: the library that reads them, where it is not this package. */
    scope(scope: Scope): this {
        this.#described.scope = scope;
        return this;
    }

    /** The meter, reading the time it starts at and each time it is read from `clock`: the host's. */
    start(clock: Clock): Meter {
        return new Meter(clock, this.#described, this.#temporality);
    }

    /** Its service, its temporality, its scope and its limits. */
    toJSON(): object {
        return { ...this.#described.toJSON(), temporality: this.#temporality };
    }
}

inspectedAs(Metering, 'Metering', (metering) => metering.toJSON());

/**
 * What counts its own values and measures, and reads them as metrics. It sends nothing on its own:
 * {@link Meter.collect} reads every metric as it stands, and {@link Meter.flush} sends them to a
 * collector through a sender. It shows its temporality, how many instruments it holds, and what
 * came of what it sent: what they count is its collector's to see.
 */
export class Meter {
    readonly #clock: Clock;
    readonly #resource: Resource;
    readonly #scope: Scope;
    readonly #counts: Counting = noCounts();
    readonly #scrub: Scrub;
    readonly #temporality: Temporality;
    readonly #limits: Limits;
    /** When it started, in nanoseconds since the Unix epoch. */
    readonly #started: bigint;
    #read: bigint;
    readonly #instruments: Instrument[] = [];

    /** The meter {@link Metering.start} starts. */
    constructor(clock: Clock, described: Described, temporality: Temporality) {
        this.#clock = clock;
        this.#started = nanos(clock);
        this.#read = this.#started;
        this.#resource = described.resource();
        this.#scope = described.scope;
        this.#scrub = described.scrub;
        this.#temporality = temporality;
        this.#limits = described.limits;
    }

    /**
     * The counter `name`, which `description` says and which counts in `unit`: one that only ever
     * grows, as the number of requests does. Asked for again by the same name, the meter hands out
     * the same one.
     */
    counter(name: string, description = '', unit = ''): Counter {
        const instrument = this.#instrument({
            name,
            description,
            unit,
            kind: 'counter',
            series: [],
        });
        return new Counter(name, (added, told) => {
            // A name held by a histogram counts nothing a counter adds.
            if (instrument.kind === 'counter') {
                const series = seriesOf(instrument.series, this.#room(instrument, told), () => 0n);
                series.whole = saturated(series.whole + added);
                series.since = saturated((series.since ?? 0n) + added);
            }
        });
    }

    /**
     * The histogram `name`, which `description` says and which measures in `unit`, its buckets
     * bounded by `bounds`: those that are numbers, in rising order, each once. Asked for again by
     * the same name, the meter hands out the same one, with the bounds it was first given.
     */
    histogram(
        name: string,
        description = '',
        unit = '',
        bounds: readonly number[] = DEFAULT_BOUNDS,
    ): Histogram {
        // In the order of every double, `-0` before `0`, and each once, as the first of those equal.
        const sorted = bounds
            .filter((bound) => Number.isFinite(bound))
            .sort(
                (one, other) =>
                    one - other || Number(Object.is(other, -0)) - Number(Object.is(one, -0)),
            );
        const kept = sorted.filter((bound, at) => at === 0 || bound !== sorted[at - 1]);
        const instrument = this.#instrument({
            name,
            description,
            unit,
            kind: 'histogram',
            bounds: kept,
            series: [],
        });
        return new Histogram(name, (value, told) => {
            // A name held by a counter counts nothing a histogram measures.
            if (instrument.kind === 'histogram') {
                const held = instrument.bounds;
                const series = seriesOf(instrument.series, this.#room(instrument, told), () =>
                    none(held),
                );
                count(series.whole, held, value);
                series.since ??= none(held);
                count(series.since, held, value);
            }
        });
    }

    /**
     * Every metric as it stands now, in the order its instrument was first asked for: each set of
     * attributes a point. A metric of no point is left out. Of a meter whose temporality is delta,
     * each point is what came since it was last read, a set that was told nothing since is left out,
     * and reading it starts the next interval.
     */
    collect(): Metric[] {
        const now = nanos(this.#clock);
        const delta = this.#temporality === 'delta';
        const start = delta ? this.#read : this.#started;
        this.#read = now;
        return this.#metrics(
            this.#temporality,
            (series) => {
                if (!delta) {
                    return series.whole;
                }
                const since = series.since;
                series.since = undefined;
                return since;
            },
            start,
            now,
        );
    }

    /**
     * Every metric as it stands now, counted from when the meter started, whatever its temporality:
     * what Prometheus reads. Reading it starts no interval.
     */
    cumulative(): Metric[] {
        return this.#metrics(
            'cumulative',
            (series) => series.whole,
            this.#started,
            nanos(this.#clock),
        );
    }

    /** The temporality its points count by. */
    temporality(): Temporality {
        return this.#temporality;
    }

    /**
     * Every metric as {@link Meter.collect} reads it, written as the request that sends it to
     * `endpoint`; none where there is no point to send. What is taken is the caller's to send, and
     * to hand back to {@link Meter.settle} with its answer. Of a meter whose temporality is delta,
     * what is taken is not read again, whatever came of its send.
     */
    take(endpoint: Endpoint): Export | undefined {
        const metrics = this.collect();
        const points = metrics.reduce((sum, metric) => sum + pointsOf(metric), 0);
        if (points === 0) {
            return undefined;
        }
        const body =
            endpoint.encoding === 'json'
                ? utf8(jsonMetrics(this.#resource, this.#scope, metrics))
                : protoMetrics(this.#resource, this.#scope, metrics);
        this.#counts.ended += points;
        return endpoint.exported('metrics', points, body);
    }

    /**
     * Counts what `answer` says came of the `records` points an export sent, and gives how many the
     * collector took.
     *
     * @throws {@link ExportError} where the collector did not answer, or answered with a status
     *     other than a success; its points are counted as failed
     */
    settle(records: number, answer: HttpResponse | HttpError): number {
        let taken: number;
        try {
            taken = settled('metrics', records, answer);
        } catch (error) {
            settleCounts(this.#counts, records, error as ExportError);
            throw error;
        }
        settleCounts(this.#counts, records, taken);
        return taken;
    }

    /**
     * Takes every metric as it is called and sends it to `endpoint` through `send`, and gives how
     * many points the collector took; none sent where there is none to send. A send that throws
     * anything but an `HttpError` counts its points as failed, and is thrown on.
     *
     * @throws {@link ExportError} as {@link Meter.settle} says
     */
    async flush(endpoint: Endpoint, send: Send): Promise<number> {
        const taken = this.take(endpoint);
        if (taken === undefined) {
            return 0;
        }
        return this.settle(taken.records, await answered(send, taken, this.#counts));
    }

    /** What came of every point taken so far. */
    counts(): Counts {
        return { ...this.#counts };
    }

    /**
     * Every metric as Prometheus' text exposition reads it: counted from when the meter started,
     * whatever its temporality, so that reading it starts no interval and takes nothing an export
     * would send.
     */
    prometheus(): string {
        return prometheusText(this.cumulative());
    }

    /**
     * The set of attributes `told` is counted under in `instrument`: itself where the instrument
     * holds it or has room for it, and the set that says it overflowed where it has none.
     */
    #room(instrument: Instrument, told: Iterable<readonly [string, Value]>): Attribute[] {
        const attributes = this.#attributes(told);
        const series: readonly Series<unknown>[] = instrument.series;
        const held = series.some((one) => same(one.attributes, attributes));
        const room = held || series.length < this.#limits.mostSeries() - 1;
        return room ? attributes : this.#attributes([[OVERFLOW, true]]);
    }

    /** Its temporality, how many instruments it holds, and what came of what it sent. */
    toJSON(): object {
        return {
            temporality: this.#temporality,
            instruments: this.#instruments.length,
            counts: this.counts(),
        };
    }

    /** The instrument the meter holds of the name of `instrument`, which is added where it holds none. */
    #instrument(instrument: Instrument): Instrument {
        const held = this.#instruments.find((one) => one.name === instrument.name);
        if (held !== undefined) {
            return held;
        }
        this.#instruments.push(instrument);
        return instrument;
    }

    /** `told`, passed through the redactor, each key once and in the order of the keys' bytes, so that a set told in another order is the same set. */
    #attributes(told: Iterable<readonly [string, Value]>): Attribute[] {
        const [attributes] = scrubbedAll(
            this.#scrub,
            told,
            this.#limits.mostAttributes(),
            this.#limits.mostValue(),
        );
        return attributes.sort((one, other) => byBytes(one.key, other.key));
    }

    /** Every metric of a point, each series read as `read` reads it, counting from `start` and read at `time`. */
    #metrics(
        temporality: Temporality,
        read: <T>(series: Series<T>) => T | undefined,
        start: bigint,
        time: bigint,
    ): Metric[] {
        const metrics: Metric[] = [];
        for (const instrument of this.#instruments) {
            const { name, description, unit } = instrument;
            let data: Data;
            if (instrument.kind === 'counter') {
                const points = instrument.series.flatMap((series): NumberPoint[] => {
                    const sum = read(series);
                    if (sum === undefined) {
                        return [];
                    }
                    // Math.min takes no bigint, so the most is kept by a comparison.
                    const value = sum > MOST_I64 ? MOST_I64 : sum; // NOSONAR(S7766)
                    return [
                        {
                            attributes: series.attributes,
                            start,
                            time,
                            value: { kind: 'int', value },
                        },
                    ];
                });
                data = { kind: 'sum', temporality, monotonic: true, points };
            } else {
                const bounds = instrument.bounds;
                const points = instrument.series.flatMap((series): HistogramPoint[] => {
                    const counted = read(series);
                    return counted === undefined
                        ? []
                        : [
                              {
                                  attributes: series.attributes,
                                  start,
                                  time,
                                  bounds,
                                  counted: copied(counted),
                              },
                          ];
                });
                data = { kind: 'histogram', temporality, points };
            }
            if (data.points.length > 0) {
                metrics.push({ name, description, unit, data });
            }
        }
        return metrics;
    }
}

inspectedAs(Meter, 'Meter', (meter) => meter.toJSON());

/** Whether the sets `one` and `other` are the same set of attributes. */
function same(one: readonly Attribute[], other: readonly Attribute[]): boolean {
    return (
        one.length === other.length &&
        other.every((attribute, at) => one[at]?.equals(attribute) === true)
    );
}

/** The series of `attributes` among `series`, added holding `empty` where there is none. */
function seriesOf<T>(
    series: Series<T>[],
    attributes: readonly Attribute[],
    empty: () => T,
): Series<T> {
    const found = series.find((held) => same(held.attributes, attributes));
    if (found !== undefined) {
        return found;
    }
    const added: Series<T> = { attributes, whole: empty(), since: undefined };
    series.push(added);
    return added;
}

/**
 * A sum that only ever grows, told by its attributes: as many requests answered, as many bytes
 * sent. Each counter of the same name counts into the same sum. It shows its name: what it counted
 * is its meter's.
 */
export class Counter {
    /** Its name. */
    readonly name: string;
    readonly #add: (added: bigint, told: Iterable<readonly [string, Value]>) => void;

    /** A counter is handed out by {@link Meter.counter}, which says what adding to it does. */
    constructor(
        name: string,
        add: (added: bigint, told: Iterable<readonly [string, Value]>) => void,
    ) {
        this.name = name;
        this.#add = add;
    }

    /**
     * Adds `value` to the sum of the set `attributes`, each passed through the meter's redactor.
     *
     * @throws RangeError where `value` is no whole number from 0 to what 64 bits hold
     */
    add(value: number | bigint, attributes: Iterable<readonly [string, Value]> = []): void {
        this.#add(whole(value), attributes);
    }

    /** Its name. */
    toJSON(): object {
        return { name: this.name };
    }
}

inspectedAs(Counter, 'Counter', (counter) => counter.toJSON());

/**
 * What is measured of each piece of work, told by its attributes, in buckets: how long a request
 * took, how large a body was. Each histogram of the same name counts into the same buckets. It shows
 * its name: what it counted is its meter's.
 */
export class Histogram {
    /** Its name. */
    readonly name: string;
    readonly #record: (value: number, told: Iterable<readonly [string, Value]>) => void;

    /** A histogram is handed out by {@link Meter.histogram}, which says what measuring with it does. */
    constructor(
        name: string,
        record: (value: number, told: Iterable<readonly [string, Value]>) => void,
    ) {
        this.name = name;
        this.#record = record;
    }

    /**
     * Counts `value` in the buckets of the set `attributes`, each passed through the meter's
     * redactor. A value that is no number, or is infinite, is none a sum can hold, and is passed
     * over.
     */
    record(value: number, attributes: Iterable<readonly [string, Value]> = []): void {
        if (Number.isFinite(value)) {
            this.#record(value, attributes);
        }
    }

    /** Its name. */
    toJSON(): object {
        return { name: this.name };
    }
}

inspectedAs(Histogram, 'Histogram', (histogram) => histogram.toJSON());

/**
 * `value` as a count a counter adds.
 *
 * @throws RangeError where it is no whole number from 0 to what 64 bits hold
 */
function whole(value: number | bigint): bigint {
    let read = -1n;
    if (typeof value === 'bigint') {
        read = value;
    } else if (Number.isSafeInteger(value)) {
        read = BigInt(value);
    }
    if (read < 0n || read > MOST_U64) {
        throw new RangeError(
            `a counter adds a whole number from 0 to ${MOST_U64.toString()}, not ${String(value)}`,
        );
    }
    return read;
}

/** `value`, or the most 64 bits hold where it is past them. */
function saturated(value: bigint): bigint {
    return value > MOST_U64 ? MOST_U64 : value;
}
