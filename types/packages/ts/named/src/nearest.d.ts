/**
 * How many edits a misspelt name may be from a known one and still be taken for it: one edit for
 * every `lettersPerEdit` characters of the misspelt name, and never fewer than `fewest`.
 *
 * A short name has few letters to go wrong, so a share of its length alone would allow it none,
 * and `fewest` lets a two-letter name still find its one-letter slip. A long name has room for
 * more slips, and a share of its length lets it have them.
 */
export declare class Budget {
    #private;
    /**
     * One edit, or one for every three characters of a longer name: a slip in a short name, and a
     * few in a long one, but not a name that shares only some of its letters.
     */
    static readonly STANDARD: Budget;
    private constructor();
    /**
     * A budget of `fewest` edits, or one for every `lettersPerEdit` characters of the misspelt name
     * where that is more; a `RangeError` where either is no count. A `lettersPerEdit` of 0 allows
     * no share of the length, and `fewest` edits alone.
     */
    static of(fewest: number, lettersPerEdit: number): Budget;
    /** The fewest edits it allows any name. */
    fewest(): number;
    /** How many characters of a name each further edit takes, or 0 where the length allows none. */
    lettersPerEdit(): number;
    /** How many edits it allows `name`, counted from its characters, each a code point. */
    allows(name: string): number;
    /** How many edits it allows a name of `length` characters. @internal */
    allowed(length: number): number;
}
/**
 * The name of `known` that `name` most likely meant: the one fewest edits from it, within what
 * `budget` allows `name`, or nothing where no name is that near.
 *
 * Every count is of characters, Unicode scalar values, as Rust counts a `char`: a string is
 * iterated by its code points, never by its UTF-16 units, so a name of astral letters drifts no
 * further than one of ASCII, and half a character is U+FFFD, as every implementation reads a text.
 *
 * Letters are compared without their case, ASCII's alone: a name typed in another case is the
 * commonest slip there is, and Unicode's full folding differs with the version of Unicode each
 * runtime has, and would give each another answer. Where two names are equally near, one that `name`
 * is the start of wins, compared without ASCII's case: whoever typed `Ki` meant `KiB` and not `kB`,
 * since the letters typed are the ones meant and the slip is in what was left out. Of names still
 * equal, the first in `known` is the one: the caller orders `known` to say which it would rather
 * suggest. The name is answered as `known` writes it.
 *
 * No name is compared further than the budget: one whose length alone differs by more is passed
 * over uncounted, and a count stops once every way on is over it, so a long name costs no more than
 * the known names it is near.
 */
export declare function nearest(name: string, known: Iterable<string>, budget?: Budget): string | undefined;
/**
 * How many characters must be inserted, removed or replaced to make `one` into `other`: their
 * Levenshtein distance, in characters, each a code point. Case counts: `a` and `A` are one edit
 * apart.
 */
export declare function edits(one: string, other: string): number;
/**
 * How many characters must be inserted, removed or replaced to make `one` into `other`, where that is
 * at most `most`, or `undefined` where it is more: {@link edits} within a bound, over characters
 * already split, each a code point, so that a name compared with many is split once. Case counts.
 *
 * Only the cells of the table that are `most` or fewer from its diagonal are counted, since no way
 * through another stays within the bound, and a count stops once every way on is over it. The work
 * is in proportion to the shorter's length times `most`, and two whose lengths alone differ by more
 * are answered at once.
 */
export declare function within(one: readonly string[], other: readonly string[], most: number): number | undefined;
