// Busy times: the stretches a calendar's events take within a window, and the stretches of a
// free/busy answer, as the Rust crate merges and reads them.

import { epochNanos, upper } from '@nightworksio/lunarlight-shared';

import { IcalError, whole } from './error.ts';
import type { Expansion, Window } from './expand.ts';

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

/**
 * The stretches a calendar's events take within a window, and whether a bound cut it short.
 *
 * A time that is taken is never called free in silence. An event that cannot be read, a stranger's
 * invitation among them, takes a time nobody knows, so {@link Busy.periods} refuses where one is
 * passed over, and a caller that offers the rest all the same asks for what is taken
 * {@link Busy.atLeast}.
 */
export class Busy {
    /**
     * Every stretch known to be taken, as {@link Busy.periods} lists them, whatever is missing.
     * Where {@link Busy.unread} has any, or it is {@link Busy.cutShort}, a time in none of them may
     * be taken too, and is not to be called free without saying so.
     */
    readonly atLeast: readonly BusyPeriod[];
    /**
     * Why each event that is passed over cannot be read, and on which line, in the order of the
     * file. Nobody knows what time it takes.
     */
    readonly unread: readonly IcalError[];
    /** Whether the expansion of the events was cut short, so that there may be more. */
    readonly cutShort: boolean;

    /** @internal */
    constructor(
        atLeast: readonly BusyPeriod[],
        { unread, cutShort }: Pick<Expansion, 'unread' | 'cutShort'>,
    ) {
        this.atLeast = atLeast;
        this.unread = unread;
        this.cutShort = cutShort;
    }

    /**
     * Every stretch, `BUSY` or `BUSY-TENTATIVE`, in the order they start, those of one type merged
     * where they overlap or touch: all of them, so that what is in none of them is free.
     *
     * @throws {IcalError} where one may be missing: why the first event of the file that cannot be
     *   read is not, or `cut_short` where a bound of work was met
     */
    periods(): readonly BusyPeriod[] {
        whole(this.unread);
        if (this.cutShort) {
            throw new IcalError('cut_short');
        }
        return this.atLeast;
    }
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
 * The stretches the occurrences of `expansion` take within `window`: of each event that is not `TRANSPARENT` and not
 * `CANCELLED`, as RFC 5545 has `OPAQUE` the default, `BUSY-TENTATIVE` where it is `TENTATIVE` and
 * `BUSY` otherwise, each cut to the window and merged.
 */
export function busy(expansion: Expansion, window: Window): Busy {
    const periods: BusyPeriod[] = [];
    for (const occurrence of expansion.occurrences) {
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
    return new Busy(merged(periods), expansion);
}
