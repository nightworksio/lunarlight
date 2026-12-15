// Metrics written as Prometheus' text exposition format, version 0.0.4, for a process that a
// Prometheus server scrapes.
//
// A name is written as Prometheus reads one: each character it does not take, such as the `.`
// OpenTelemetry's names hold, is a `_`, and one that begins with a digit begins with a `_` before it.
// A counter's samples are named with `_total` after, as OpenTelemetry writes a monotonic sum for
// Prometheus; a sum that may fall is a gauge. A histogram's buckets are written as Prometheus counts
// them, each holding every value at most its bound, with `+Inf` last. A number is written as
// ECMAScript writes it, so that every language writes the same text, and one that is no number or is
// infinite as Prometheus spells it.

import type { Attribute } from './attribute.ts';
import type { Metric } from './metric.ts';

/** The media type of what {@link prometheusText} writes. */
export const PROMETHEUS = 'text/plain; version=0.0.4; charset=utf-8';

/**
 * `metrics` as Prometheus' text, each metric's lines together, a line feed after each line.
 * Prometheus reads every counter as counted from when the process started, so the points handed
 * over are cumulative, as a meter's `cumulative` reads them whatever its temporality.
 */
export function prometheusText(metrics: readonly Metric[]): string {
    let out = '';
    for (const metric of metrics) {
        const base = name(metric.name);
        const data = metric.data;
        if (data.kind === 'sum') {
            const total = base.endsWith('_total') ? base : `${base}_total`;
            const [named, kind] = data.monotonic ? [total, 'counter'] : [base, 'gauge'];
            out += head(named, metric.description, kind);
            for (const point of data.points) {
                const value = point.value;
                const shown = value.kind === 'int' ? value.value.toString() : double(value.value);
                out += `${named}${labels(point.attributes)} ${shown}\n`;
            }
        } else {
            out += head(base, metric.description, 'histogram');
            for (const point of data.points) {
                const counted = point.counted;
                let below = 0n;
                const bounds = [...point.bounds.map(double), '+Inf'];
                counted.buckets.forEach((bucket, at) => {
                    below += bucket;
                    out += `${base}_bucket${labels(point.attributes, bounds[at])} ${below.toString()}\n`;
                });
                out += `${base}_sum${labels(point.attributes)} ${double(counted.sum)}\n`;
                out += `${base}_count${labels(point.attributes)} ${counted.count.toString()}\n`;
            }
        }
    }
    return out;
}

/** The lines that say what a metric is: its help, where it has any, and its type. */
function head(name: string, description: string, kind: string): string {
    const help = description.replaceAll('\\', '\\\\').replaceAll('\n', '\\n');
    return `${description === '' ? '' : `# HELP ${name} ${help}\n`}# TYPE ${name} ${kind}\n`;
}

/**
 * `attributes` as a sample's labels, `le` among them where a bucket has one; nothing where there
 * are none. Attributes whose keys are written alike are one label, their values joined by `;` in
 * the order of their keys, as OpenTelemetry joins them.
 */
function labels(attributes: readonly Attribute[], le?: string): string {
    const joined: [string, string][] = [];
    for (const attribute of attributes) {
        const key = label(attribute.key);
        const value = shown(attribute);
        const held = joined.find(([kept]) => kept === key);
        if (held === undefined) {
            joined.push([key, value]);
        } else {
            held[1] += `;${value}`;
        }
    }
    if (le !== undefined) {
        joined.push(['le', le]);
    }
    if (joined.length === 0) {
        return '';
    }
    const written = joined.map(([key, value]) => {
        const escaped = value
            .replaceAll('\\', '\\\\')
            .replaceAll('"', '\\"')
            .replaceAll('\n', '\\n');
        return `${key}="${escaped}"`;
    });
    return `{${written.join(',')}}`;
}

/** The value of `attribute` as a label's value is written. */
function shown(attribute: Attribute): string {
    const held = attribute.held();
    return held.kind === 'double' ? double(held.value) : String(held.value);
}

/** `text` as a metric's name: each character but a letter, a digit, `_` and `:` written as `_`, and a `_` before a digit that begins it. */
function name(text: string): string {
    return written(text, /[A-Za-z0-9_:]/u);
}

/** `text` as a label's name: each character but a letter, a digit and `_` written as `_`, and a `_` before a digit that begins it. */
function label(text: string): string {
    return written(text, /[A-Za-z0-9_]/u);
}

/** `text`, each character `taken` does not take written as `_`, with a `_` before a digit that begins it. */
function written(text: string, taken: RegExp): string {
    const out = Array.from(text, (character) => (taken.test(character) ? character : '_')).join('');
    return /^[0-9]/u.test(out) ? `_${out}` : out;
}

/** The double `value` as Prometheus reads it. */
function double(value: number): string {
    if (Number.isFinite(value)) {
        return String(value);
    }
    if (Number.isNaN(value)) {
        return 'NaN';
    }
    return value > 0 ? '+Inf' : '-Inf';
}
