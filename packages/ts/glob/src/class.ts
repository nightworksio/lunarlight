// A class of a glob, `[a-z]` or `[!.]`, and the sets of characters a glob's tokens take, as ranges
// of scalar values.

/** What parts the segments of a path. */
export const SLASH = '/';
/** What closes a class. */
const CLOSE = ']';
/** What takes the next character as itself, where escapes are read. */
export const ESCAPE = '\\';

/** A run of scalar values, its first and its last. */
export type Range = readonly [number, number];

/** The largest Unicode scalar value. */
const LAST = 0x10_ffff;
/** The code points that are no character, which no text holds: the halves of a pair in UTF-16. */
const SURROGATES: Range = [0xd800, 0xdfff];
/**
 * Every character, as ranges of scalar values: every code point but the surrogates, so that a
 * wildcard and a negated class meet another only where a path can.
 */
export const ANY: readonly Range[] = [
    [0, 0xd7ff],
    [0xe000, LAST],
];
/** A `/`, as a range of scalar values. */
export const SLASH_RANGE: Range = [0x2f, 0x2f];

/** The scalar value of the one character `character` is. */
export function point(character: string): number {
    return character.codePointAt(0) ?? 0;
}

/**
 * A class: the characters it is written with, each a range, and whether it takes those or every
 * other.
 */
export class Class {
    readonly negated: boolean;
    readonly ranges: readonly Range[];

    constructor(negated: boolean, ranges: readonly Range[]) {
        this.negated = negated;
        this.ranges = ranges;
    }

    /** Whether it takes `character`: never a `/` where the glob is read over segments. */
    takes(character: string, segments: boolean): boolean {
        const value = point(character);
        const member = this.ranges.some(([low, high]) => low <= value && value <= high);
        return !(segments && character === SLASH) && member !== this.negated;
    }

    /** Whether a range of it ends below where it starts, and holds nothing. */
    backward(): boolean {
        return this.ranges.some(([low, high]) => low > high);
    }

    /** The characters it takes, as ranges of scalar values in order, none touching another. */
    set(segments: boolean): Range[] {
        const members = normal(this.ranges);
        // A range written across the surrogates holds no more than the characters on either side of
        // them: a path is text, and holds no surrogate.
        const taken = this.negated ? without(ANY, members) : without(members, [SURROGATES]);
        return segments ? without(taken, [SLASH_RANGE]) : taken;
    }
}

/**
 * The class `characters` hold from `at`, just past its `[`, up to its `]`, and the place past it;
 * `undefined` where it never closes.
 */
export function readClass(
    characters: readonly string[],
    at: number,
    escapes: boolean,
): readonly [Class, number] | undefined {
    const negated = characters[at] === '!' || characters[at] === '^';
    const start = negated ? at + 1 : at;
    const ranges: Range[] = [];
    let on = start;
    for (;;) {
        const written = characters[on];
        // A `]` closes it once it holds a member: a first one is a member itself.
        if (written === CLOSE && on > start) {
            return [new Class(negated, ranges), on + 1];
        }
        const low = member(characters, on, escapes);
        if (low === undefined) {
            return undefined;
        }
        const [first, after] = low;
        // A `-` before the `]` is a member of its own, and one at the end of the glob leaves the
        // class unclosed, read as a range or not.
        const high =
            characters[after] === '-' && characters[after + 1] !== CLOSE
                ? member(characters, after + 1, escapes)
                : [first, after];
        if (high === undefined) {
            return undefined;
        }
        ranges.push([first, high[0]]);
        on = high[1];
    }
}

/**
 * The member a class's `characters` write at `at`, as its scalar value, and the place past it:
 * where it is an escape, the character after it. `undefined` where there is none.
 */
function member(
    characters: readonly string[],
    at: number,
    escapes: boolean,
): readonly [number, number] | undefined {
    const written = characters[at];
    const escaped = escapes && written === ESCAPE;
    const taken = escaped ? characters[at + 1] : written;
    if (taken === undefined) {
        return undefined;
    }
    return [point(taken), escaped ? at + 2 : at + 1];
}

/** `ranges` in order, each joined with any it touches, and none whose end is below its start. */
export function normal(ranges: readonly Range[]): Range[] {
    const sorted = ranges
        .filter(([low, high]) => low <= high)
        .toSorted(([low], [other]) => low - other);
    const joined: [number, number][] = [];
    for (const [low, high] of sorted) {
        const last = joined.at(-1);
        if (last !== undefined && low <= last[1] + 1) {
            last[1] = Math.max(last[1], high);
        } else {
            joined.push([low, high]);
        }
    }
    return joined;
}

/** The values of `from` that are not in `taken`, both in order as {@link normal} writes them. */
export function without(from: readonly Range[], taken: readonly Range[]): Range[] {
    const left: Range[] = [];
    for (const [low, high] of from) {
        let start = low;
        for (const [cutLow, cutHigh] of taken) {
            if (cutHigh < start || cutLow > high) {
                continue;
            }
            if (cutLow > start) {
                left.push([start, cutLow - 1]);
            }
            // Once `start` is past `high`, every cut after this one begins past it too, as `taken`
            // is in order and none of its ranges touches another: those cuts are passed over above.
            start = cutHigh + 1;
        }
        if (start <= high) {
            left.push([start, high]);
        }
    }
    return left;
}
