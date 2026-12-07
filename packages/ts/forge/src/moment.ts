// A moment to the nanosecond, read from RFC 3339 and written back in UTC as the Rust crate writes it.

/** The earliest moment that is read, in seconds since 1970: -009999-01-02T01:59:59Z. */
const EARLIEST = -377_705_023_201;

/** The latest second that is read, in seconds since 1970: 9999-12-30T22:00:00Z. */
const LATEST = 253_402_207_200;

/** The largest offset that is read, in seconds: 25:59:59. */
const MOST_OFFSET = 25 * 3_600 + 59 * 60 + 59;

/**
 * A date, a time and an offset, as RFC 3339 writes them and as the Rust crate also reads them: a
 * year of four digits or a sign and six, the date's and the time's separators each written
 * throughout or nowhere, `T`, `t` or a space between them, the minutes and the seconds each where
 * what comes before them is, a fraction of up to nine digits after `.` or `,`, and `Z`, `z` or a
 * signed offset of hours, minutes and seconds; and after it, any RFC 9557 annotations, which
 * {@link annotated} reads.
 */
const WRITTEN =
    /^(?:([+-])(\d{6})|(\d{4}))(-?)(\d{2})\4(\d{2})[Tt ](\d{2})(?:(:?)(\d{2})(?:\8(\d{2})(?:[.,](\d{1,9}))?)?)?(?:[Zz]|([+-])(\d{2})(?:(:?)(\d{2})(?:\14(\d{2})(?:[.,](\d{1,9}))?)?)?)(\[[^\n]*)?$/;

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
     * The moment `text` writes, as RFC 3339 does, with any offset; a second of 60 is read as 59.
     * Nothing where it writes none, or one before -009999-01-02T01:59:59Z or after
     * 9999-12-30T22:00:00.999999999Z.
     */
    static parse(text: string): Moment | undefined {
        const found = WRITTEN.exec(text);
        if (found === null || !annotated(found[18] ?? '')) {
            return undefined;
        }
        const [, sign, signed, plain, , month, day, hour, , minute, second, fraction] = found;
        // A year with a sign is written in six digits, and none of them is a year less than zero.
        const negative = sign === '-';
        const year = plain === undefined ? (negative ? -1 : 1) * Number(signed) : Number(plain);
        const [months, days, hours] = [Number(month), Number(day), Number(hour)];
        const minutes = Number(minute ?? 0);
        const written = Number(second ?? 0);
        const offset = offsetOf(found[12], found[13], found[15], found[16], found[17]);
        if (
            (negative && year === 0) ||
            offset === undefined ||
            year > 9999 ||
            year < -9999 ||
            months < 1 ||
            months > 12 ||
            days < 1 ||
            days > daysIn(year, months) ||
            hours > 23 ||
            minutes > 59 ||
            written > 60
        ) {
            return undefined;
        }
        // A leap second is read as the second before it, as the Rust crate reads one.
        const seconds =
            daysFrom(year, months, days) * 86_400 +
            hours * 3_600 +
            minutes * 60 +
            Math.min(written, 59) -
            offset;
        if (seconds < EARLIEST || seconds > LATEST) {
            return undefined;
        }
        return new Moment(seconds, Number((fraction ?? '').padEnd(9, '0')));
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
        const fraction = String(this.nanos).padStart(9, '0').replace(/0+$/, '');
        return (
            `${date}-${time[0] ?? ''}-${time[1] ?? ''}T${time[2] ?? ''}:${time[3] ?? ''}:${time[4] ?? ''}` +
            `${fraction === '' ? '' : `.${fraction}`}Z`
        );
    }

    /** The moment as JSON: {@link Moment.toString}. */
    toJSON(): string {
        return this.toString();
    }
}

/** A part of a time zone's name in an annotation, as RFC 9557 writes one. */
const ZONE_PART = '[_.A-Za-z][_.+\\-0-9A-Za-z]*';

/** A time zone's offset in an annotation, to the minute. */
const ZONE_OFFSET = /^\[!?[+-]([0-9]{2})(?::([0-9]{2})|([0-9]{2}))?\]/;

/** The first part of a time zone's name in an annotation, which may be a key's instead. */
const ZONE_FIRST = new RegExp(`^\\[!?${ZONE_PART}`);

/** A time zone's name in an annotation. */
const ZONE_NAME = new RegExp(`^\\[!?${ZONE_PART}(?:/${ZONE_PART})*\\]`);

/** An annotation of a key and its values, flagged `!` where it is critical. */
const ANNOTATION = /^\[(!?)[_a-z][_\-0-9a-z]*=[0-9A-Za-z]+(?:-[0-9A-Za-z]+)*\]/;

/**
 * Whether `rest`, what follows a moment, is RFC 9557's annotations as the Rust crate takes them:
 * first a time zone, by its name or its offset to the minute, critical or not, and then keys with
 * their values, none of them critical, as none is acted on. A time zone is read and not held
 * against the offset, which alone says the moment.
 */
function annotated(rest: string): boolean {
    if (rest === '') {
        return true;
    }
    let at = 0;
    const offset = ZONE_OFFSET.exec(rest);
    const first = ZONE_FIRST.exec(rest);
    if (/^\[!?[+-]/.test(rest)) {
        if (offset === null || Number(offset[1]) > 25 || Number(offset[2] ?? offset[3] ?? 0) > 59) {
            return false;
        }
        at = offset[0].length;
    } else if (first === null) {
        return false;
    } else if (rest[first[0].length] !== '=') {
        // A name followed by `=` is a key: there is no time zone, and the key is read below.
        const zone = ZONE_NAME.exec(rest);
        if (zone === null) {
            return false;
        }
        at = zone[0].length;
    }
    while (at < rest.length) {
        const annotation = ANNOTATION.exec(rest.slice(at));
        if (annotation === null || annotation[1] === '!') {
            return false;
        }
        at += annotation[0].length;
    }
    return true;
}

/** The offset written, in seconds east of UTC, where it is one that is read; none is UTC. */
function offsetOf(
    sign: string | undefined,
    hours: string | undefined,
    minutes: string | undefined,
    seconds: string | undefined,
    fraction: string | undefined,
): number | undefined {
    if (sign === undefined || hours === undefined) {
        return 0;
    }
    const [h, m, s] = [Number(hours), Number(minutes ?? 0), Number(seconds ?? 0)];
    if (h > 25 || m > 59 || s > 59) {
        return undefined;
    }
    const rounded = Number((fraction ?? '').padEnd(9, '0')) >= 500_000_000 ? 1 : 0;
    const total = h * 3_600 + m * 60 + s + rounded;
    if (total > MOST_OFFSET) {
        return undefined;
    }
    return sign === '-' ? -total : total;
}

/** How many days `month` of `year` has. */
function daysIn(year: number, month: number): number {
    const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
    switch (month) {
        case 2:
            return leap ? 29 : 28;
        case 4:
        case 6:
        case 9:
        case 11:
            return 30;
        default:
            return 31;
    }
}

/** The days from 1970-01-01 to the date, in the proleptic Gregorian calendar. */
function daysFrom(year: number, month: number, day: number): number {
    const shifted = month <= 2 ? year - 1 : year;
    const era = Math.trunc((shifted >= 0 ? shifted : shifted - 399) / 400);
    const ofEra = shifted - era * 400;
    const ofYear = Math.trunc((153 * (month + (month > 2 ? -3 : 9)) + 2) / 5) + day - 1;
    return (
        era * 146_097 +
        ofEra * 365 +
        Math.trunc(ofEra / 4) -
        Math.trunc(ofEra / 100) +
        ofYear -
        719_468
    );
}

/** The year, the month and the day `days` after 1970-01-01. */
function civil(days: number): readonly [number, number, number] {
    const shifted = days + 719_468;
    const era = Math.trunc((shifted >= 0 ? shifted : shifted - 146_096) / 146_097);
    const ofEra = shifted - era * 146_097;
    const yearOfEra = Math.trunc(
        (ofEra -
            Math.trunc(ofEra / 1_460) +
            Math.trunc(ofEra / 36_524) -
            Math.trunc(ofEra / 146_096)) /
            365,
    );
    const ofYear =
        ofEra - (365 * yearOfEra + Math.trunc(yearOfEra / 4) - Math.trunc(yearOfEra / 100));
    const at = Math.trunc((5 * ofYear + 2) / 153);
    const month = at < 10 ? at + 3 : at - 9;
    return [
        yearOfEra + era * 400 + (month <= 2 ? 1 : 0),
        month,
        ofYear - Math.trunc((153 * at + 2) / 5) + 1,
    ];
}

/** `value` modulo `by`, from none to less than `by`, whatever the sign of `value`. */
function floorMod(value: number, by: number): number {
    return ((value % by) + by) % by;
}
