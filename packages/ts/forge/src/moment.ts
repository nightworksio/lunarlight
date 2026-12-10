// A moment to the nanosecond, read from RFC 3339 and written back in UTC as the Rust crate writes it.

import { civil } from '@nightworksio/lunarlight-bytes';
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
    /** The whole seconds since 1970 began, in UTC. */
    readonly seconds: number;
    /** The nanoseconds after them, from 0 to 999 999 999. */
    readonly nanos: number;

    private constructor(seconds: number, nanos: number) {
        this.seconds = seconds;
        this.nanos = nanos;
    }

    /**
     * The moment `text` writes, as RFC 3339 does, with any offset, read by `timestamp` of the http
     * package, as every package reads one; a second of 60 is read as 59. Nothing where it writes none, or one before -009999-01-02T01:59:59Z or after
     * 9999-12-30T22:00:00.999999999Z.
     */
    static parse(text: string): Moment | undefined {
        const read = timestamp(text);
        return read === undefined ? undefined : new Moment(...read);
    }

    /** The moment `at` is, to the millisecond it holds. */
    static of(at: Date): Moment {
        const milliseconds = at.getTime();
        const seconds = Math.floor(milliseconds / 1_000);
        return new Moment(seconds, (milliseconds - seconds * 1_000) * 1_000_000);
    }

    /** The moment, to the millisecond: any nanoseconds after it are left out. */
    toDate(): Date {
        return new Date(this.seconds * 1_000 + Math.floor(this.nanos / 1_000_000));
    }

    /**
     * The moment as the Rust crate writes it: RFC 3339 in UTC, `Z` at the end, and the fraction of
     * its second, where it has one, without the zeros at its end.
     */
    toString(): string {
        const within = floorMod(this.seconds, 86_400);
        const [year, month, day] = civil((this.seconds - within) / 86_400);
        const date =
            year < 0 ? `-${String(-year).padStart(6, '0')}` : String(year).padStart(4, '0');
        const time = [month, day, Math.trunc(within / 3_600), Math.trunc((within % 3_600) / 60)]
            .concat(within % 60)
            .map((part) => String(part).padStart(2, '0'));
        const fraction = trimmedEnd(String(this.nanos).padStart(9, '0'), '0');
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

/**
 * `text` without the run of `character` at its end, read a character at a time from the end, where
 * a pattern anchored at the end would be tried again from every character of a long run.
 */
export function trimmedEnd(text: string, character: string): string {
    let end = text.length;
    while (text.charAt(end - 1) === character) {
        end -= 1;
    }
    return text.slice(0, end);
}
