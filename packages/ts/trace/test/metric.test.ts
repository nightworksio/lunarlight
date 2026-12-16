import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { HttpError, type HttpResponse } from '@nightworksio/lunarlight-http';
import { Redactor } from '@nightworksio/lunarlight-redact';
import { expect, test } from 'vitest';

import {
    Endpoint,
    ExportError,
    type HistogramPoint,
    Limits,
    type Metric,
    Metering,
    Resource,
    Scope,
    histogramPoint,
    jsonMetrics,
    numberPoint,
    pointsOf,
    prometheusText,
    protoMetrics,
} from '../src/index.ts';

const COLLECTOR = 'https://collector.example/v1/metrics';
const OK: HttpResponse = { status: 200, headers: [], body: '{}' };

test('a counter adds whole numbers, and refuses any other', () => {
    const meter = new Metering('notes', new Redactor(), 'cumulative')
        .resource('region', 'eu')
        .scope(new Scope('mine'))
        .start(new StoppedClock(new Date(1)));
    const counter = meter.counter('requests');
    counter.add(2n ** 64n - 1n);
    counter.add(5);
    expect(() => {
        counter.add(-1);
    }).toThrow(RangeError);
    expect(() => {
        counter.add(0.5);
    }).toThrow('a counter adds a whole number');
    expect(() => {
        counter.add(2n ** 64n);
    }).toThrow(RangeError);
    expect(meter.prometheus()).toBe(
        '# TYPE requests_total counter\nrequests_total 9223372036854775807\n',
    );
    expect([JSON.stringify(counter), inspect(counter)]).toEqual([
        '{"name":"requests"}',
        "Counter { name: 'requests' }",
    ]);
    expect(meter.temporality()).toBe('cumulative');
    expect(inspect(meter)).toContain('instruments: 1');
});

test('a histogram counts what is a number, in bounds read in order and once', () => {
    const meter = new Metering('notes', new Redactor(), 'cumulative').start(
        new StoppedClock(new Date(1)),
    );
    const histogram = meter.histogram('sizes', '', '', [2, NaN, 0, -0, 1, 2, Infinity]);
    histogram.record(NaN);
    histogram.record(Infinity);
    histogram.record(1);
    histogram.record(3);
    expect(meter.prometheus()).toBe(
        '# TYPE sizes histogram\nsizes_bucket{le="0"} 0\nsizes_bucket{le="1"} 1\nsizes_bucket{le="2"} 1\nsizes_bucket{le="+Inf"} 2\nsizes_sum 4\nsizes_count 2\n',
    );
    const bare = meter.histogram('bare', 'what it is', 's', []);
    bare.record(1, [['a', 1]]);
    expect(meter.collect().map(pointsOf)).toEqual([1, 1]);
    expect([JSON.stringify(histogram), inspect(bare)]).toEqual([
        '{"name":"sizes"}',
        "Histogram { name: 'bare' }",
    ]);
    // An instrument of another kind under the name counts nothing.
    meter.counter('sizes').add(1);
    meter.counter('requests');
    meter.histogram('requests').record(1);
    expect(meter.collect().map((metric) => metric.name)).toEqual(['sizes', 'bare']);
});

test('a meter sends what it read, and counts what came of it', async () => {
    const endpoint = Endpoint.json(COLLECTOR);
    const meter = new Metering('notes', new Redactor(), 'delta')
        .limits(new Limits())
        .start(new StoppedClock(new Date(1)));
    const counter = meter.counter('requests', 'how many', '{request}');
    expect(meter.take(endpoint)).toBeUndefined();
    expect(await meter.flush(endpoint, () => OK)).toBe(0);
    counter.add(1);
    expect(await meter.flush(endpoint, () => OK)).toBe(1);
    counter.add(1);
    await expect(
        meter.flush(endpoint, () => ({ status: 500, headers: [], body: null })),
    ).rejects.toBeInstanceOf(ExportError);
    counter.add(1);
    await expect(
        meter.flush(endpoint, () => {
            throw new Error('given up');
        }),
    ).rejects.toThrow('given up');
    counter.add(1);
    await expect(
        meter.flush(endpoint, () => {
            throw new HttpError('broken', COLLECTOR, 'cut');
        }),
    ).rejects.toBeInstanceOf(ExportError);
    expect(meter.counts()).toEqual(expect.objectContaining({ ended: 4, sent: 1, failed: 3 }));
    // A histogram told nothing since it was last read sends nothing of it.
    const histogram = meter.histogram('sizes');
    histogram.record(1);
    expect(meter.take(endpoint)?.records).toBe(1);
    counter.add(1);
    expect(meter.collect().map((metric) => metric.name)).toEqual(['requests']);
});

test('a metric made elsewhere is written as one a meter reads', () => {
    const redactor = new Redactor();
    const limits = new Limits();
    const gauge: Metric = {
        name: 'load',
        description: '',
        unit: '',
        data: {
            kind: 'sum',
            temporality: 'cumulative',
            monotonic: false,
            points: [
                numberPoint(redactor, limits, [['host', 'a']], 1n, 2n, {
                    kind: 'double',
                    value: 0.5,
                }),
                numberPoint(redactor, limits, [], 1n, 2n, { kind: 'double', value: NaN }),
            ],
        },
    };
    const spread: Metric = {
        name: 'spread',
        description: '',
        unit: '',
        data: {
            kind: 'histogram',
            temporality: 'delta',
            points: [
                histogramPoint(redactor, limits, [], 1n, 2n, [1], {
                    count: 0n,
                    sum: -Infinity,
                    min: undefined,
                    max: undefined,
                    buckets: [0n, 0n, 1n],
                }),
            ],
        },
    };
    const flat: Metric = {
        name: 'flat',
        description: '',
        unit: '',
        data: {
            kind: 'histogram',
            temporality: 'cumulative',
            points: [
                histogramPoint(redactor, limits, [], 1n, 2n, [], {
                    count: 1n,
                    sum: Infinity,
                    min: 1,
                    max: 1,
                    buckets: [],
                }),
            ],
        },
    };
    expect(prometheusText([gauge, spread, flat])).toBe(
        '# TYPE load gauge\nload{host="a"} 0.5\nload NaN\n# TYPE spread histogram\nspread_bucket{le="1"} 0\nspread_bucket{le="+Inf"} 0\nspread_sum -Inf\nspread_count 0\n# TYPE flat histogram\nflat_bucket{le="+Inf"} 0\nflat_sum +Inf\nflat_count 1\n',
    );
    expect(
        jsonMetrics(Resource.of(redactor, limits, 'notes', []), new Scope(), [spread]),
    ).toContain('"count":"0","sum":"-Infinity","bucketCounts":["0","0"],"explicitBounds":[1]}');
    const resource = Resource.of(redactor, limits, 'notes', []);
    expect(jsonMetrics(resource, new Scope(), [gauge])).toContain(
        '"sum":{"dataPoints":[{"startTimeUnixNano":"1","timeUnixNano":"2","asDouble":0.5,"attributes":[{"key":"host","value":{"stringValue":"a"}}]},{"startTimeUnixNano":"1","timeUnixNano":"2","asDouble":"NaN"}],"aggregationTemporality":2}',
    );
    expect(protoMetrics(resource, new Scope(), [gauge, spread, flat]).length).toBeGreaterThan(0);
    // Metrics, and the points of a histogram, are each a member of their list.
    const twice: Metric = {
        ...spread,
        data: {
            kind: 'histogram',
            temporality: 'delta',
            points: [...histogramPoints(spread), ...histogramPoints(spread)],
        },
    };
    const read = JSON.parse(jsonMetrics(resource, new Scope(), [gauge, twice])) as {
        resourceMetrics: [{ scopeMetrics: [{ metrics: { histogram?: { dataPoints: [] } }[] }] }];
    };
    const metrics = read.resourceMetrics[0].scopeMetrics[0].metrics;
    expect([metrics.length, metrics[1]?.histogram?.dataPoints.length]).toEqual([2, 2]);
});

/** The points of `metric`, a histogram. */
function histogramPoints(metric: Metric): HistogramPoint[] {
    return metric.data.kind === 'histogram' ? [...metric.data.points] : [];
}
