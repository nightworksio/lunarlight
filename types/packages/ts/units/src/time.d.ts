/** A unit of time, by its one symbol: a millisecond, a second, a minute, an hour, a day, a week. */
export type TimeUnit = 'ms' | 's' | 'm' | 'h' | 'd' | 'w';
/** Every unit of time, smallest first. A month and a year are no fixed length, and none of them. */
export declare const TIME_UNITS: readonly TimeUnit[];
/** How many milliseconds one `unit` is. */
export declare function millisecondsOf(unit: TimeUnit): number;
/**
 * The most milliseconds a length of time is: 2⁵³ − 1, the most a JavaScript number holds whole,
 * about 285,000 years, which every language reads alike.
 */
export declare const MOST_MILLISECONDS: number;
/** Why a text is not a length of time or a rate. */
export type TimeReason = 'empty' | 'too_long' | 'number' | 'unit' | 'ambiguous' | 'too_large' | 'rate' | 'zero' | 'too_many';
/** Every reason, in the order the Rust crate declares them, with what it says. */
export declare const TIME_KINDS: readonly (readonly [TimeReason, string])[];
/**
 * Why a text is not a length of time or a rate: the kind of fault and nothing else, so it may be
 * printed wherever the text may not.
 */
export declare class TimeError extends Error {
    readonly name = "TimeError";
    /** The reason's name, the same in every language. */
    readonly kind: TimeReason;
    /**
     * Where a unit there is not is a slip of a symbol, as `hh` is of `h`, that symbol. It is one of
     * the units' own symbols, so the error still holds nothing of the text.
     */
    readonly meant: TimeUnit | undefined;
    /** @internal */
    constructor(kind: TimeReason, meant?: TimeUnit);
}
/**
 * The unit `written` is the symbol of: refused as `ambiguous` where it is a symbol in another case,
 * since `M` is a month to some programs, and as `unit` for anything else, nothing among it, with the
 * symbol it most likely meant.
 */
export declare function readTimeUnit(written: string): TimeUnit;
/**
 * The length of time `text` writes, in milliseconds: a whole number and a unit's symbol, as it is
 * written, case included, with ASCII white space around both and between them. None at all, `0s`, is
 * a length like any other. A {@link TimeError} says why a text is no length: a number that is not
 * digits alone, no unit or an unknown one, a symbol in another case, or more than
 * {@link MOST_MILLISECONDS}.
 */
export declare function readDuration(text: string): number;
/**
 * `milliseconds` in the largest unit that holds it whole, as `90m`, `2d` or `1500ms`; none at all is
 * `0s`. A fraction of a millisecond is left off. {@link readDuration} reads it back.
 *
 * @throws {RangeError} where it is not a number of at least 0 and at most {@link MOST_MILLISECONDS}
 */
export declare function writeDuration(milliseconds: number): string;
/**
 * How many of something are allowed in a length of time: `120/m` is 120 in each minute. It is
 * written as it was read, `120/m` and not `2/s`: the unit says the window it is counted over.
 */
export declare class Rate {
    /** How many, at least one. */
    readonly count: number;
    /** In how long. */
    readonly per: TimeUnit;
    private constructor();
    /**
     * The rate `text` writes: a whole count, a slash and a unit, ASCII white space allowed around
     * each. A {@link TimeError} says why a text is no rate.
     */
    static read(text: string): Rate;
    /** Whether it allows more than `other` over any length of time: `3/s` exceeds `120/m`. */
    exceeds(other: Rate): boolean;
    /** The count, a slash and the unit: `120/m`. */
    toString(): string;
}
