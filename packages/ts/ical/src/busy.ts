// Busy times: the stretches a calendar's events take within a window, and the stretches of a
// free/busy answer, as the Rust crate merges and reads them.

import { epochNanos, upper } from '@nightworksio/lunarlight-shared';

import type { Occurrence, Window } from './expand.ts';

/** What a stretch of time is, as `FBTYPE` says, by the word RFC 5545 writes it as. */
export type BusyType = 'FREE' | 'BUSY' | 'BUSY-UNAVAILABLE' | 'BUSY-TENTATIVE';

/** Every type, in the order RFC 5545 lists them, which stretches that start at once are answered in. */
export const BUSY_TYPES: readonly BusyType[] = [
    'FREE',
    'BUSY',
    'BUSY-UNAVAILABLE',
    'BUSY-TENTATIVE',
];

/** The type `word` names, in any case; `BUSY` for a word it does not know, as RFC 5545 asks. */
export function busyTypeOf(word: string): BusyType {
    return BUSY_TYPES.find((kind) => kind === upper(word)) ?? 'BUSY';
}

/**
 * A stretch of time of one type, from an instant up to but not including another, each in
 * nanoseconds from 1970: a stretch cut to a {@link Window} starts or ends where the window does,
 * which may be a part of a millisecond past a second.
 */
export interface BusyPeriod {
    readonly kind: BusyType;
    readonly from: bigint;
    readonly until: bigint;
}

/** Which of `a` and `b` comes first, as a sort compares them: below nothing where `a` does. */
function order(a: bigint, b: bigint): number {
    return Number(a - b);
}

/** `one` and `other`, the earlier first: a sort of two keeps both. */
function ordered(one: bigint, other: bigint): readonly [bigint, bigint] {
    return [one, other].sort(order) as [bigint, bigint];
}

/** The earlier of `one` and `other`. */
function earlier(one: bigint, other: bigint): bigint {
    return ordered(one, other)[0];
}

/** The later of `one` and `other`. */
function later(one: bigint, other: bigint): bigint {
    return ordered(one, other)[1];
}

/** The stretches a calendar's events take within a window, and whether a bound cut it short. */
export interface Busy {
    readonly periods: readonly BusyPeriod[];
    readonly cutShort: boolean;
}

/**
 * `periods` as one list without overlaps: of each type, two that overlap or touch become one, and
 * one that takes no time is left out. Sorted by where they start, those that start at once in the
 * order of {@link BUSY_TYPES}.
 */
export function merged(periods: readonly BusyPeriod[]): BusyPeriod[] {
    const rank = (period: BusyPeriod): number => BUSY_TYPES.indexOf(period.kind);
    const sorted = periods
        .filter((period) => period.until > period.from)
        .sort((a, b) => rank(a) - rank(b) || order(a.from, b.from));
    const out: BusyPeriod[] = [];
    for (const period of sorted) {
        const last = out.at(-1);
        if (last?.kind === period.kind && period.from <= last.until) {
            out[out.length - 1] = {
                kind: last.kind,
                from: last.from,
                until: later(last.until, period.until),
            };
        } else {
            out.push(period);
        }
    }
    // The sort is stable, so periods that start together keep the order of their kinds.
    return out.sort((a, b) => order(a.from, b.from));
}

/**
 * The stretches `occurrences` take within `window`: of each event that is not `TRANSPARENT` and not
 * `CANCELLED`, as RFC 5545 has `OPAQUE` the default, `BUSY-TENTATIVE` where it is `TENTATIVE` and
 * `BUSY` otherwise, each cut to the window and merged.
 */
export function busy(occurrences: readonly Occurrence[], window: Window): BusyPeriod[] {
    const periods: BusyPeriod[] = [];
    for (const occurrence of occurrences) {
        const [status, transparency] = [occurrence.event.status(), occurrence.event.transparency()];
        if (transparency !== 'TRANSPARENT' && status !== 'CANCELLED') {
            const [starts, ends] = [epochNanos(occurrence.starts), epochNanos(occurrence.ends)];
            periods.push({
                kind: status === 'TENTATIVE' ? 'BUSY-TENTATIVE' : 'BUSY',
                from: later(starts, window.from),
                until: earlier(ends, window.until),
            });
        }
    }
    return merged(periods);
}
