// What is taken whole: the lines a span starts in, and the markers a span holds.
import { append } from '@nightworksio/lunarlight-shared';

import { lines } from './breaks.ts';
import { type Range, firstOf } from './scan.ts';
import { MARKER, type Span } from './span.ts';

/** `markers`, in the order they start, those that share text made one. */
export function together(markers: readonly Range[]): Range[] {
    const sorted = markers.toSorted(([one], [other]) => one - other);
    const apart: [number, number][] = [];
    let last: [number, number] | undefined;
    for (const [start, end] of sorted) {
        if (last !== undefined && start < last[1]) {
            last[1] = Math.max(last[1], end);
        } else {
            last = [start, end];
            apart.push(last);
        }
    }
    return apart;
}

/** The lines of `text` in which one of `spans` starts, and the markers of the others. */
export function wholeLines(text: Uint8Array, spans: readonly Span[]): Span[] {
    const sorted = spans.toSorted((one, other) => one.start - other.start);
    const whole: Span[] = [];
    let next = 0;
    for (const [start, end] of lines(text, 0, text.length)) {
        const first = next;
        while ((sorted[next]?.start ?? Infinity) <= end) {
            next++;
        }
        const found = sorted.slice(first, next);
        const span = found.find(({ order }) => order !== MARKER);
        append(whole, span ? [{ start, end, order: span.order, part: true }] : found);
    }
    return whole;
}

/**
 * Whether `start` to `end` holds whole each of `markers`, which are in order and apart, that it
 * shares text with, and is none of them. It is written as one marker with those it holds, in which
 * no reading after finds it again; one that is a marker itself would be found by every reading.
 */
export function holdsWhole(markers: readonly Range[], start: number, end: number): boolean {
    const first = firstOf(markers, ([, last]) => last > start);
    return markers
        .slice(first)
        .filter(([from]) => from < end)
        .every(([from, to]) => start <= from && to <= end && !(start === from && end === to));
}

/** Whether one of `ranges`, which are in order and apart, shares text with `start` to `end`. */
export function meets(ranges: readonly Range[], start: number, end: number): boolean {
    const next = ranges[firstOf(ranges, ([, last]) => last > start)];
    return (next?.[0] ?? Infinity) < end;
}
