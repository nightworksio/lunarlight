// A moment to the nanosecond, read from RFC 3339 and written back in UTC as the Rust crate writes it.

import {
    dateAt,
    epochNanos,
    nanosPast,
    secondIn,
    trimmedEnd,
} from '@nightworksio/lunarlight-shared';
import { civil } from '@nightworksio/lunarlight-calendar';
import { timestamp } from '@nightworksio/lunarlight-http';

/**
 * A moment, to the nanosecond: when an issue, a pull request, a commit or a release was made,
 * changed or closed, as a forge writes it.
 *
 * It is read from RFC 3339, with any offset, and written back in UTC as the Rust crate writes it,
 * so every language says the same moment in the same words. A `Date` holds no more than
 * milliseconds, and a forge may write nanoseconds.
 */
export class Moment {
    /**
     * The nanoseconds since 1970 began, in UTC, as `Temporal.Instant` holds them and as every
     * package holds an instant to the nanosecond.
     */
    readonly epochNanoseconds: bigint;

    private constructor(epochNanoseconds: bigint) {
        this.epochNanoseconds = epochNanoseconds;
    }

    /**
     * The moment `text` writes, as RFC 3339 does, with any offset, read by `timestamp` of the http
     * package, as every package reads one; a second of 60 is read as 59. Nothing where it writes
     * none, or one before -009999-01-02T01:59:59Z or after 9999-12-30T22:00:00.999999999Z.
     */
    static parse(text: string): Moment | undefined {
        const read = timestamp(text);
        return read === undefined ? undefined : new Moment(read);
    }

    /**
     * The moment `epochNanoseconds` after 1970 began, in UTC, as a poll's cursor holds its mark.
     *
     * @internal
     */
    static at(epochNanoseconds: bigint): Moment {
        return new Moment(epochNanoseconds);
    }

    /**
     * The moment `at` is, to the millisecond it holds.
     *
     * @throws {RangeError} where `at` is an Invalid Date, which is no moment
     */
    static of(at: Date): Moment {
        return new Moment(epochNanos(at));
    }

    /** The moment, to the millisecond: any nanoseconds after it are left out. */
    toDate(): Date {
        return dateAt(this.epochNanoseconds);
    }

    /**
     * The moment as the Rust crate writes it: RFC 3339 in UTC, `Z` at the end, and the fraction of
     * its second, where it has one, without the zeros at its end.
     */
    toString(): string {
        const seconds = secondIn(this.epochNanoseconds);
        const within = floorMod(seconds, 86_400);
        const [year, month, day] = civil((seconds - within) / 86_400);
        const date =
            year < 0 ? `-${String(-year).padStart(6, '0')}` : String(year).padStart(4, '0');
        const time = [month, day, Math.trunc(within / 3_600), Math.trunc((within % 3_600) / 60)]
            .concat(within % 60)
            .map((part) => String(part).padStart(2, '0'));
        const fraction = trimmedEnd(String(nanosPast(this.epochNanoseconds)).padStart(9, '0'), '0');
        const second = fraction === '' ? '' : `.${fraction}`;
        return `${date}-${time.slice(0, 2).join('-')}T${time.slice(2).join(':')}${second}Z`;
    }

    /** The moment as JSON: {@link Moment.toString}. */
    toJSON(): string {
        return this.toString();
    }
}

/** `value` modulo `by`, from none to less than `by`, whatever the sign of `value`. */
function floorMod(value: number, by: number): number {
    return ((value % by) + by) % by;
}
