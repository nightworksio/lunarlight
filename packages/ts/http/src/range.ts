// Byte ranges (RFC 9110 §14) as the Rust crate's `range` module reads, writes and answers them:
// the part of a whole a request asks for in its `Range`, the part a `206` answers with in its
// `Content-Range`, how a whole of known length answers, and whether what came back is the part
// that was asked for. A reader that seeks must be handed exactly the bytes it asked for: a server
// that answers a range with the whole would hand it the wrong bytes at the right place. Only
// `bytes` are read, every position is a byte counted from 0 and held in 64 bits as a bigint, and a
// part's last byte is in it.

import {
    MOST_U64,
    RefusedAt,
    isDigit,
    least,
    lower,
    trimmedEnd,
} from '@nightworksio/lunarlight-shared';

import { tokenAt } from './field.ts';
import type { HttpResponse } from './response.ts';
import { type Headers, headerValues } from './retry.ts';

/** The digits of the greatest number of 64 bits, which no greater number is written in. */
const MOST_U64_DIGITS = String(MOST_U64).length;

/** The most ranges one `Range` is read with: a longer list is answered whole. */
export const MOST_RANGES = 100;

/** The one unit of a range RFC 9110 defines. */
const BYTES = 'bytes';

/** What makes a `Range` or a `Content-Range` one that is not read, by its name in every language. */
export type ByteRangeKind = 'unit' | 'malformed' | 'number' | 'backwards' | 'beyond' | 'too_many';

const SAYS: Readonly<Record<ByteRangeKind, string>> = {
    unit: 'a range is counted in bytes, and no other unit is read',
    malformed: 'the range is not written as RFC 9110 writes one',
    number: 'a byte of a range is past what 64 bits count',
    backwards: "a range's last byte comes before its first",
    beyond: 'the whole ends before the part it is said to hold',
    too_many: 'a Range names more ranges than are read',
};

/** Why a `Range` or a `Content-Range` was not read, and the byte of the field the fault is at. */
export class ByteRangeError extends RefusedAt<ByteRangeKind> {
    override readonly name = 'ByteRangeError';

    /** @internal */
    constructor(kind: ByteRangeKind, at: number) {
        super(kind, SAYS[kind], at);
    }
}

/** What makes an answer another than the one asked for, by its name in every language. */
export type PartKind =
    'partial' | 'whole' | 'unsatisfiable' | 'status' | 'content_range' | 'other_part';

const PART_SAYS: Readonly<Record<PartKind, string>> = {
    partial: 'a part came back where the whole was asked for',
    whole: 'the whole came back where a part was asked for',
    unsatisfiable: 'no part asked for is in the whole',
    status: 'the status answers no request for bytes',
    content_range: 'a partial answer has no one Content-Range that names a part',
    other_part: 'the part that came back is not the part asked for',
};

/**
 * Why an answer of `status` to a request for a part is not one: the whole for a 200, a part that
 * cannot be had for a 416, and any other status as one that answers no request for a part.
 */
function unpartial(status: number): PartKind {
    if (status === 200) {
        return 'whole';
    }
    return status === 416 ? 'unsatisfiable' : 'status';
}

/** Why what came back is not what was asked for. */
export class PartError extends Error {
    override readonly name = 'PartError';
    /** The kind's name, the same in every language. */
    readonly kind: PartKind;

    /** @internal */
    constructor(kind: PartKind) {
        super(PART_SAYS[kind]);
        this.kind = kind;
    }
}

/** `value`, which a caller gives as a byte's position or a length: within what 64 bits count. */
function position(value: bigint): bigint {
    if (value < 0n || value > MOST_U64) {
        throw new RangeError(`${value} is no position 64 bits count`);
    }
    return value;
}

/** A part of a whole: its first byte and its last, both in it, the last no earlier than the first. */
export class Part {
    readonly #first: bigint;
    readonly #last: bigint;

    private constructor(first: bigint, last: bigint) {
        this.#first = first;
        this.#last = last;
    }

    /** The part from `first` to `last`; nothing where `last` comes before `first`. */
    static of(first: bigint, last: bigint): Part | undefined {
        return position(last) < position(first) ? undefined : new Part(first, last);
    }

    /** Its first byte. */
    first(): bigint {
        return this.#first;
    }

    /** Its last byte. */
    last(): bigint {
        return this.#last;
    }

    /** How many bytes it is, up to what 64 bits count, as the Rust crate counts them. */
    length(): bigint {
        const span = this.#last - this.#first;
        // The part of every byte 64 bits count is one byte longer than they count.
        return span === MOST_U64 ? MOST_U64 : span + 1n;
    }
}

/**
 * One range of bytes a request asks for (RFC 9110 §14.1.1): from a byte to the end, from a byte to
 * a byte, or the last bytes of the whole.
 */
export class ByteRange {
    readonly #first: bigint | undefined;
    readonly #last: bigint | undefined;
    /** How many of the last bytes it asks for, where it has no first byte; 0 where it has one. */
    readonly #suffix: bigint;

    private constructor(first: bigint | undefined, last: bigint | undefined, suffix: bigint) {
        this.#first = first;
        this.#last = last;
        this.#suffix = suffix;
    }

    /**
     * Every byte from `first` to the end. From byte 0 it asks for the whole, which a request asks
     * for with no `Range` at all, and is answered `200`.
     */
    static startingAt(first: bigint): ByteRange {
        return new ByteRange(position(first), undefined, 0n);
    }

    /** The bytes from `first` to `last`, both in it; nothing where `last` comes before `first`. */
    static span(first: bigint, last: bigint): ByteRange | undefined {
        return position(last) < position(first) ? undefined : new ByteRange(first, last, 0n);
    }

    /**
     * `length` bytes from `first`, as a reader that knows how much it wants asks; nothing where
     * `length` is 0, which asks for no byte, or the last byte is past what 64 bits count.
     */
    static reading(first: bigint, length: bigint): ByteRange | undefined {
        const last = position(first) + position(length) - 1n;
        return length === 0n || last > MOST_U64 ? undefined : new ByteRange(first, last, 0n);
    }

    /** The last `length` bytes of the whole; nothing where `length` is 0, which no whole answers. */
    static suffix(length: bigint): ByteRange | undefined {
        return position(length) === 0n ? undefined : new ByteRange(undefined, undefined, length);
    }

    /** @internal A suffix of `length` bytes, 0 among them, as a `Range` may write one. */
    static readSuffix(length: bigint): ByteRange {
        return new ByteRange(undefined, undefined, length);
    }

    /** The first byte it asks for, where it names one: none for a suffix. */
    first(): bigint | undefined {
        return this.#first;
    }

    /** The last byte it asks for, where it names one. */
    last(): bigint | undefined {
        return this.#last;
    }

    /** How many of the last bytes it asks for, where it is a suffix. */
    suffixLength(): bigint | undefined {
        return this.#first === undefined ? this.#suffix : undefined;
    }

    /**
     * The part of a whole of `length` bytes it asks for, where any byte it asks for is there (RFC
     * 9110 §14.1.2): from its first byte to its last or the whole's, whichever comes first, or the
     * last bytes of the whole, as many as there are.
     */
    within(length: bigint): Part | undefined {
        if (length === 0n) {
            return undefined;
        }
        const end = length - 1n;
        if (this.#first === undefined) {
            const suffix = this.#suffix;
            return Part.of(length - least(suffix, length), end);
        }
        return Part.of(this.#first, least(this.#last ?? end, end));
    }

    /** The range as a `Range` writes it: `0-99`, `100-` or `-500`. */
    toString(): string {
        return this.#first === undefined
            ? `-${this.#suffix}`
            : `${this.#first}-${this.#last ?? ''}`;
    }
}

/** How a server answers a request for ranges of a whole of known length. */
export interface RangeAnswer {
    /** The status it is answered with: `200`, `206` or `416`. */
    readonly status: 200 | 206 | 416;
    /** The `Content-Range` it is answered with, where it has one. */
    readonly contentRange: ContentRange | undefined;
}

/** The ranges of a request's `Range` (RFC 9110 §14.2), one at least, in the order written. */
export class ByteRanges {
    readonly #ranges: readonly ByteRange[];

    private constructor(ranges: readonly ByteRange[]) {
        this.#ranges = ranges;
    }

    /** The one range `range`. */
    static one(range: ByteRange): ByteRanges {
        return new ByteRanges([range]);
    }

    /** `ranges`, in order; nothing where there are none, or more than {@link MOST_RANGES}. */
    static of(ranges: readonly ByteRange[]): ByteRanges | undefined {
        return ranges.length === 0 || ranges.length > MOST_RANGES
            ? undefined
            : new ByteRanges([...ranges]);
    }

    /**
     * `field` read as a `Range`, as the Rust crate's `ByteRanges::read` reads it: `bytes=` and a list
     * of ranges, the unit in any case, each `first-last`, `first-` or `-length`, the list's commas
     * between spaces or tabs, and an empty element passed over. A {@link ByteRangeError} is at the
     * first byte of the fault; every character before it is ASCII, so its place is its byte.
     */
    static read(field: string): ByteRanges {
        const reading = new Reader(field);
        reading.unit();
        reading.expect('=');
        const ranges: ByteRange[] = [];
        for (;;) {
            reading.space();
            if (reading.eat(',')) {
                continue;
            }
            if (reading.done()) {
                break;
            }
            if (ranges.length === MOST_RANGES) {
                throw new ByteRangeError('too_many', reading.at);
            }
            ranges.push(reading.range());
            reading.space();
            if (!reading.done()) {
                reading.expect(',');
            }
        }
        if (ranges.length === 0) {
            throw new ByteRangeError('malformed', reading.at);
        }
        return new ByteRanges(ranges);
    }

    /** Each range, in the order it was written. */
    ranges(): readonly ByteRange[] {
        return this.#ranges;
    }

    /**
     * How a whole of `length` bytes answers these ranges: one range of them that is there as that
     * part, `206`; the whole, `200`, where several are there, as RFC 9110 lets a server pass over a
     * `Range`; and `416` with the whole's length where none is. A whole of no bytes has no part a
     * `Content-Range` can name, so where a suffix asks for some of it the whole, empty, is answered.
     */
    answer(length: bigint): RangeAnswer {
        const parts = this.#ranges.flatMap((range) => range.within(position(length)) ?? []);
        const [part] = parts;
        if (part !== undefined) {
            return parts.length === 1
                ? { status: 206, contentRange: ContentRange.of(part, length) }
                : WHOLE;
        }
        // A suffix of some bytes asks for a part of any whole but an empty one.
        const someOfNothing = this.#ranges.some((range) => (range.suffixLength() ?? 0n) > 0n);
        return someOfNothing
            ? WHOLE
            : { status: 416, contentRange: ContentRange.unsatisfied(length) };
    }

    /** The ranges as a `Range` writes them: `bytes=0-99, 200-`. */
    toString(): string {
        return `${BYTES}=${this.#ranges.join(', ')}`;
    }
}

/** The whole, answered `200`. */
const WHOLE: RangeAnswer = { status: 200, contentRange: undefined };

/**
 * What a response's `Content-Range` says (RFC 9110 §14.4): the part it holds of a whole and that
 * whole's length where it is known, or, in a `416`, the length of a whole no part asked for is in.
 */
export class ContentRange {
    readonly #part: Part | undefined;
    readonly #complete: bigint | undefined;

    private constructor(part: Part | undefined, complete: bigint | undefined) {
        this.#part = part;
        this.#complete = complete;
    }

    /**
     * `part` of a whole of `complete` bytes, or of a whole whose length is not known; nothing where
     * the whole ends before the part does.
     */
    static of(part: Part, complete?: bigint): ContentRange | undefined {
        return complete !== undefined && position(complete) <= part.last()
            ? undefined
            : new ContentRange(part, complete);
    }

    /** The `Content-Range` of a `416`: a whole of `complete` bytes, which holds no part asked for. */
    static unsatisfied(complete: bigint): ContentRange {
        return new ContentRange(undefined, position(complete));
    }

    /**
     * `field` read as a `Content-Range`, as the Rust crate's `ContentRange::read` reads it: `bytes`,
     * in any case, a space, the part as `first-last` or `*`, a `/`, and the whole's length or `*`,
     * not both `*`. A {@link ByteRangeError} is at the first byte of the fault.
     */
    static read(field: string): ContentRange {
        const reading = new Reader(field);
        reading.unit();
        reading.expect(' ');
        let part: Part | undefined;
        if (!reading.eat('*')) {
            const firstAt = reading.at;
            const first = reading.number();
            reading.expect('-');
            const last = reading.number();
            part = Part.of(first, last);
            if (part === undefined) {
                throw new ByteRangeError('backwards', firstAt);
            }
        }
        reading.expect('/');
        const completeAt = reading.at;
        let range: ContentRange | undefined;
        if (part === undefined) {
            range = ContentRange.unsatisfied(reading.number());
        } else {
            range = ContentRange.of(part, reading.eat('*') ? undefined : reading.number());
            if (range === undefined) {
                throw new ByteRangeError('beyond', completeAt);
            }
        }
        if (!reading.done()) {
            throw new ByteRangeError('malformed', reading.at);
        }
        return range;
    }

    /** The part it holds, or nothing in a `416`. */
    part(): Part | undefined {
        return this.#part;
    }

    /** The whole's length, where it says. */
    complete(): bigint | undefined {
        return this.#complete;
    }

    /**
     * The range as a `Content-Range` writes it: `bytes 0-99/1000`, its part of a whole whose length
     * is not known with `*` for the length, or a `416`'s with `*` for the part.
     */
    toString(): string {
        const part = this.#part === undefined ? '*' : `${this.#part.first()}-${this.#part.last()}`;
        return `${BYTES} ${part}/${this.#complete ?? '*'}`;
    }
}

/**
 * How a server answers a request made with `method` and `headers` for a whole of `length` bytes,
 * as {@link ByteRanges.answer} answers its `Range`: the whole to any method but `GET`, and where
 * the request has no `Range`, more than one, or one that cannot be read. An `If-Range` is the
 * caller's to weigh first.
 */
export function rangeAnswer(method: string, headers: Headers, length: bigint): RangeAnswer {
    const [field, more] = headerValues(headers, 'range');
    if (method !== 'GET' || field === undefined || more !== undefined) {
        return WHOLE;
    }
    let ranges: ByteRanges;
    try {
        ranges = ByteRanges.read(field);
    } catch {
        return WHOLE;
    }
    return ranges.answer(length);
}

/** What came back for a request: the whole, as it was asked for, or the part asked for. */
export type Received = 'whole' | ContentRange;

/**
 * What came back as `response` for a request that asked for `asked`, where it is what was asked
 * for, as the Rust crate's `range::received` holds it: the whole where nothing was asked, or the
 * part asked for, which starts where the range starts and ends where it ends, or at the end of a
 * whole whose length is said; a suffix is the last bytes of a whole whose length is said. A
 * {@link PartError} says why anything else is not.
 */
export function rangeReceived(asked: ByteRange | undefined, response: HttpResponse): Received {
    const { status } = response;
    if (asked === undefined) {
        if (status === 200) {
            return 'whole';
        }
        throw new PartError(status === 206 ? 'partial' : 'status');
    }
    if (status !== 206) {
        throw new PartError(unpartial(status));
    }
    const [field, more] = headerValues(response.headers, 'content-range');
    let range: ContentRange | undefined;
    try {
        range = field === undefined || more !== undefined ? undefined : ContentRange.read(field);
    } catch {
        // A Content-Range that cannot be read names no part, as one that is missing names none.
    }
    const part = range?.part();
    if (range === undefined || part === undefined) {
        throw new PartError('content_range');
    }
    if (!answers(asked, part, range.complete())) {
        throw new PartError('other_part');
    }
    return range;
}

/** Whether `part` of a whole of `complete` bytes, where that is said, is the part `asked` asks for. */
function answers(asked: ByteRange, part: Part, complete: bigint | undefined): boolean {
    const endsTheWhole = complete === undefined || part.last() + 1n === complete;
    const suffix = asked.suffixLength();
    if (suffix !== undefined) {
        if (complete === undefined) {
            return false;
        }
        return endsTheWhole && part.length() === least(suffix, complete);
    }
    const first = asked.first();
    const last = asked.last();
    if (last === undefined) {
        return part.first() === first && endsTheWhole;
    }
    return part.first() === first && part.last() <= last && (part.last() === last || endsTheWhole);
}

/**
 * A field being read, and the byte of it next, past the spaces and tabs at either end of it. The
 * field is held without those at its end, so the byte of each fault is the same as in the field.
 */
class Reader {
    readonly #field: string;
    at: number;

    constructor(field: string) {
        this.#field = trimmedEnd(field, ' \t');
        let at = 0;
        while (field[at] === ' ' || field[at] === '\t') {
            at += 1;
        }
        // A field of blanks alone is read from past them, where its fault is.
        this.at = at;
    }

    /** Whether every byte has been read. */
    done(): boolean {
        return this.at >= this.#field.length;
    }

    /** Past `char`, where it is next. */
    eat(char: string): boolean {
        const next = this.#field[this.at] === char;
        if (next) {
            this.at += 1;
        }
        return next;
    }

    /** Past `char`, which must be next. */
    expect(char: string): void {
        if (!this.eat(char)) {
            throw new ByteRangeError('malformed', this.at);
        }
    }

    /** Past any spaces and tabs. */
    space(): void {
        while (this.eat(' ') || this.eat('\t')) {
            // Each is passed over as it is eaten.
        }
    }

    /** Past the unit, which is `bytes` in any case: another token is another unit. */
    unit(): void {
        const start = this.at;
        const token = tokenAt(this.#field, start);
        if (token === undefined) {
            throw new ByteRangeError('malformed', start);
        }
        this.at = token[1];
        if (lower(token[0]) !== BYTES) {
            throw new ByteRangeError('unit', start);
        }
    }

    /** The decimal number next. */
    number(): bigint {
        const start = this.at;
        let end = start;
        while (isDigit(this.#field.codePointAt(end))) {
            end += 1;
        }
        const read = this.#field.slice(start, end);
        if (read === '') {
            throw new ByteRangeError('malformed', start);
        }
        this.at = start + read.length;
        // Past twenty digits after its zeros a number is past 64 bits whatever they are, so it is
        // refused before a `BigInt` as long as the field is made of it. Zeros before it are read,
        // as the crate's `u64` reads them.
        const significant = read.slice(read.search(/[1-9]|$/u));
        if (significant.length > MOST_U64_DIGITS) {
            throw new ByteRangeError('number', start);
        }
        const number = BigInt(significant);
        if (number > MOST_U64) {
            throw new ByteRangeError('number', start);
        }
        return number;
    }

    /** The range of a `Range` next: `first-last`, `first-` or `-length`. */
    range(): ByteRange {
        const start = this.at;
        if (this.eat('-')) {
            // A suffix of no bytes is in the grammar, and no whole holds it: it is read, and
            // answers nothing.
            return ByteRange.readSuffix(this.number());
        }
        const first = this.number();
        this.expect('-');
        if (!isDigit(this.#field.codePointAt(this.at))) {
            return ByteRange.startingAt(first);
        }
        const range = ByteRange.span(first, this.number());
        if (range === undefined) {
            throw new ByteRangeError('backwards', start);
        }
        return range;
    }
}
