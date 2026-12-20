import { type System, type Unit } from './unit.ts';
/**
 * The most places after the point a size is written with. Each decimal unit is a thousand of the
 * one below it, so a fourth place says what the next unit down says better; a binary one is near
 * enough the same.
 */
export declare const MOST_PLACES = 3;
/** How many places after the point a size is written with, from 0 to {@link MOST_PLACES}. */
export declare class Places {
    #private;
    /**
     * One place: enough to tell 1.4 GB from 1.5 GB, and a size whose point is how much room there
     * is reads no better to the byte.
     */
    static readonly ONE: Places;
    private constructor();
    /** `places` places, where that is a whole number from 0 to {@link MOST_PLACES}. */
    static of(places: number): Places | undefined;
    /** How many places. */
    get(): number;
}
/**
 * A count of bytes rounded into the unit it is written in: the number and the unit.
 *
 * Written as a text it is `1.5 GB`: the number with a point, never a comma, and as many places as
 * asked for, a zero kept, then a space and the unit's symbol. A caller that writes a number the way
 * a language does, as `Intl.NumberFormat` would, takes {@link Written.whole}, {@link
 * Written.fraction} and {@link Written.unit} and writes them itself.
 */
export declare class Written {
    #private;
    private constructor();
    /**
     * `bytes` in the largest unit of `system` it fills at least one of, rounded to `places` places,
     * the nearest of two equally near being the larger; a `RangeError` where `bytes` is no count of
     * 64 bits, as Rust's `u64` holds one.
     *
     * Bytes are written whole, with no places: `512 B`. Where the number rounds up to a whole next
     * unit, it is written in that unit, so 999,999 bytes are `1.0 MB` and never `1000.0 kB`; the exa
     * units have none above them. Every step is in `bigint`, so no floating point rounds a size
     * another way: a size exactly between two that can be written, such as 1,050,000 bytes to one
     * place, is the larger, `1.1 MB`, as `Intl.NumberFormat` rounds a half by default.
     */
    static of(bytes: bigint | number, system: System, places?: Places): Written;
    /** The unit it is written in. */
    unit(): Unit;
    /** How many places it is written with: none for bytes, and as many as asked for otherwise. */
    places(): number;
    /** The number before the point. */
    whole(): bigint;
    /** The places after the point, as one number: `5n` for `1.5 GB`, and `50n` for `1.050 GB`. */
    fraction(): bigint;
    toString(): string;
}
/**
 * `bytes` written in the largest unit of `system` it fills, to `places` places, as {@link
 * Written.of} rounds it: `1.5 GB`, `1.4 GiB`, `512 B`.
 */
export declare function write(bytes: bigint | number, system: System, places?: Places): string;
/** `top ÷ bottom`, rounded to the nearest whole number, a half up. @internal */
export declare function rounded(top: bigint, bottom: bigint): bigint;
