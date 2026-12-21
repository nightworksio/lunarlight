import { RefusedAt } from '../../bytes/src/index.ts';
import type { HttpResponse } from './response.ts';
import { type Headers } from './retry.ts';
/** The most ranges one `Range` is read with: a longer list is answered whole. */
export declare const MOST_RANGES = 100;
/** What makes a `Range` or a `Content-Range` one that is not read, by its name in every language. */
export type ByteRangeKind = 'unit' | 'malformed' | 'number' | 'backwards' | 'beyond' | 'too_many';
/** Why a `Range` or a `Content-Range` was not read, and the byte of the field the fault is at. */
export declare class ByteRangeError extends RefusedAt<ByteRangeKind> {
    readonly name = "ByteRangeError";
    /** @internal */
    constructor(kind: ByteRangeKind, at: number);
}
/** What makes an answer another than the one asked for, by its name in every language. */
export type PartKind = 'partial' | 'whole' | 'unsatisfiable' | 'status' | 'content_range' | 'other_part';
/** Why what came back is not what was asked for. */
export declare class PartError extends Error {
    readonly name = "PartError";
    /** The kind's name, the same in every language. */
    readonly kind: PartKind;
    /** @internal */
    constructor(kind: PartKind);
}
/** A part of a whole: its first byte and its last, both in it, the last no earlier than the first. */
export declare class Part {
    #private;
    private constructor();
    /** The part from `first` to `last`; nothing where `last` comes before `first`. */
    static of(first: bigint, last: bigint): Part | undefined;
    /** Its first byte. */
    first(): bigint;
    /** Its last byte. */
    last(): bigint;
    /** How many bytes it is, up to what 64 bits count, as the Rust crate counts them. */
    length(): bigint;
}
/**
 * One range of bytes a request asks for (RFC 9110 §14.1.1): from a byte to the end, from a byte to
 * a byte, or the last bytes of the whole.
 */
export declare class ByteRange {
    #private;
    private constructor();
    /**
     * Every byte from `first` to the end. From byte 0 it asks for the whole, which a request asks
     * for with no `Range` at all, and is answered `200`.
     */
    static startingAt(first: bigint): ByteRange;
    /** The bytes from `first` to `last`, both in it; nothing where `last` comes before `first`. */
    static span(first: bigint, last: bigint): ByteRange | undefined;
    /**
     * `length` bytes from `first`, as a reader that knows how much it wants asks; nothing where
     * `length` is 0, which asks for no byte, or the last byte is past what 64 bits count.
     */
    static reading(first: bigint, length: bigint): ByteRange | undefined;
    /** The last `length` bytes of the whole; nothing where `length` is 0, which no whole answers. */
    static suffix(length: bigint): ByteRange | undefined;
    /** @internal A suffix of `length` bytes, 0 among them, as a `Range` may write one. */
    static readSuffix(length: bigint): ByteRange;
    /** The first byte it asks for, where it names one: none for a suffix. */
    first(): bigint | undefined;
    /** The last byte it asks for, where it names one. */
    last(): bigint | undefined;
    /** How many of the last bytes it asks for, where it is a suffix. */
    suffixLength(): bigint | undefined;
    /**
     * The part of a whole of `length` bytes it asks for, where any byte it asks for is there (RFC
     * 9110 §14.1.2): from its first byte to its last or the whole's, whichever comes first, or the
     * last bytes of the whole, as many as there are.
     */
    within(length: bigint): Part | undefined;
    /** The range as a `Range` writes it: `0-99`, `100-` or `-500`. */
    toString(): string;
}
/** How a server answers a request for ranges of a whole of known length. */
export interface RangeAnswer {
    /** The status it is answered with: `200`, `206` or `416`. */
    readonly status: 200 | 206 | 416;
    /** The `Content-Range` it is answered with, where it has one. */
    readonly contentRange: ContentRange | undefined;
}
/** The ranges of a request's `Range` (RFC 9110 §14.2), one at least, in the order written. */
export declare class ByteRanges {
    #private;
    private constructor();
    /** The one range `range`. */
    static one(range: ByteRange): ByteRanges;
    /** `ranges`, in order; nothing where there are none, or more than {@link MOST_RANGES}. */
    static of(ranges: readonly ByteRange[]): ByteRanges | undefined;
    /**
     * `field` read as a `Range`, as the Rust crate's `ByteRanges::read` reads it: `bytes=` and a list
     * of ranges, the unit in any case, each `first-last`, `first-` or `-length`, the list's commas
     * between spaces or tabs, and an empty element passed over. A {@link ByteRangeError} is at the
     * first byte of the fault; every character before it is ASCII, so its place is its byte.
     */
    static read(field: string): ByteRanges;
    /** Each range, in the order it was written. */
    ranges(): readonly ByteRange[];
    /**
     * How a whole of `length` bytes answers these ranges: one range of them that is there as that
     * part, `206`; the whole, `200`, where several are there, as RFC 9110 lets a server pass over a
     * `Range`; and `416` with the whole's length where none is. A whole of no bytes has no part a
     * `Content-Range` can name, so where a suffix asks for some of it the whole, empty, is answered.
     */
    answer(length: bigint): RangeAnswer;
    /** The ranges as a `Range` writes them: `bytes=0-99, 200-`. */
    toString(): string;
}
/**
 * What a response's `Content-Range` says (RFC 9110 §14.4): the part it holds of a whole and that
 * whole's length where it is known, or, in a `416`, the length of a whole no part asked for is in.
 */
export declare class ContentRange {
    #private;
    private constructor();
    /**
     * `part` of a whole of `complete` bytes, or of a whole whose length is not known; nothing where
     * the whole ends before the part does.
     */
    static of(part: Part, complete?: bigint): ContentRange | undefined;
    /** The `Content-Range` of a `416`: a whole of `complete` bytes, which holds no part asked for. */
    static unsatisfied(complete: bigint): ContentRange;
    /**
     * `field` read as a `Content-Range`, as the Rust crate's `ContentRange::read` reads it: `bytes`,
     * in any case, a space, the part as `first-last` or `*`, a `/`, and the whole's length or `*`,
     * not both `*`. A {@link ByteRangeError} is at the first byte of the fault.
     */
    static read(field: string): ContentRange;
    /** The part it holds, or nothing in a `416`. */
    part(): Part | undefined;
    /** The whole's length, where it says. */
    complete(): bigint | undefined;
    /**
     * The range as a `Content-Range` writes it: `bytes 0-99/1000`, its part of a whole whose length
     * is not known with `*` for the length, or a `416`'s with `*` for the part.
     */
    toString(): string;
}
/**
 * How a server answers a request made with `method` and `headers` for a whole of `length` bytes,
 * as {@link ByteRanges.answer} answers its `Range`: the whole to any method but `GET`, and where
 * the request has no `Range`, more than one, or one that cannot be read. An `If-Range` is the
 * caller's to weigh first.
 */
export declare function rangeAnswer(method: string, headers: Headers, length: bigint): RangeAnswer;
/** What came back for a request: the whole, as it was asked for, or the part asked for. */
export type Received = 'whole' | ContentRange;
/**
 * What came back as `response` for a request that asked for `asked`, where it is what was asked
 * for, as the Rust crate's `range::received` holds it: the whole where nothing was asked, or the
 * part asked for, which starts where the range starts and ends where it ends, or at the end of a
 * whole whose length is said; a suffix is the last bytes of a whole whose length is said. A
 * {@link PartError} says why anything else is not.
 */
export declare function rangeReceived(asked: ByteRange | undefined, response: HttpResponse): Received;
