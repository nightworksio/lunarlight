import { counts, lower, wellFormed } from '@nightworksio/lunarlight-shared';

/**
 * How many edits a misspelt name may be from a known one and still be taken for it: one edit for
 * every `lettersPerEdit` characters of the misspelt name, and never fewer than `fewest`, or, as
 * {@link Budget.adding} makes one, that share and `fewest` together.
 *
 * A short name has few letters to go wrong, so a share of its length alone would allow it none,
 * and `fewest` lets a two-letter name still find its one-letter slip. A long name has room for
 * more slips, and a share of its length lets it have them.
 */
export class Budget {
    /**
     * One edit, or one for every three characters of a longer name: a slip in a short name, and a
     * few in a long one, but not a name that shares only some of its letters.
     */
    static readonly STANDARD: Budget = new Budget(1, 3, false);

    readonly #fewest: number;
    readonly #lettersPerEdit: number;
    readonly #adds: boolean;

    private constructor(fewest: number, lettersPerEdit: number, adds: boolean) {
        [this.#fewest, this.#lettersPerEdit] = counts(fewest, lettersPerEdit);
        this.#adds = adds;
    }

    /**
     * A budget of `fewest` edits, or one for every `lettersPerEdit` characters of the misspelt name
     * where that is more; a `RangeError` where either is no count. A `lettersPerEdit` of 0 allows
     * no share of the length, and `fewest` edits alone.
     */
    static of(fewest: number, lettersPerEdit: number): Budget {
        return new Budget(fewest, lettersPerEdit, false);
    }

    /**
     * A budget of `fewest` edits, and one more for every `lettersPerEdit` characters of the misspelt
     * name; a `RangeError` where either is no count. It grows from the first characters on, where
     * {@link Budget.of} allows `fewest` alone until the share of the length passes it. A
     * `lettersPerEdit` of 0 adds nothing.
     */
    static adding(fewest: number, lettersPerEdit: number): Budget {
        return new Budget(fewest, lettersPerEdit, true);
    }

    /** The fewest edits it allows any name. */
    fewest(): number {
        return this.#fewest;
    }

    /** How many characters of a name each further edit takes, or 0 where the length allows none. */
    lettersPerEdit(): number {
        return this.#lettersPerEdit;
    }

    /**
     * Whether the share of the length is added to the fewest, as {@link Budget.adding} makes one, or
     * allowed in its place where it is more.
     */
    adds(): boolean {
        return this.#adds;
    }

    /** How many edits it allows `name`, counted from its characters, each a code point. */
    allows(name: string): number {
        return this.allowed(characters(name).length);
    }

    /** How many edits it allows a name of `length` characters. @internal */
    allowed(length: number): number {
        const share = this.#lettersPerEdit === 0 ? 0 : Math.floor(length / this.#lettersPerEdit);
        return this.#adds ? this.#fewest + share : Math.max(this.#fewest, share);
    }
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
export function nearest(
    name: string,
    known: Iterable<string>,
    budget: Budget = Budget.STANDARD,
): string | undefined {
    const asked = characters(lower(name));
    let most = budget.allowed(asked.length);
    // The name found, how many edits it is from `name`, and whether `name` is the start of it.
    let found: { name: string; edits: number; begun: boolean } | undefined;
    for (const candidate of known) {
        const letters = characters(lower(candidate));
        const counted = within(asked, letters, most);
        if (counted === undefined) {
            continue;
        }
        const begun = asked.every((letter, at) => letters[at] === letter);
        // Of names equally near, one `name` begins wins over one it does not, as `KiB` over `kB`
        // for `Ki`.
        if (found?.edits === counted && (found.begun || !begun)) {
            continue;
        }
        found = { name: candidate, edits: counted, begun };
        // After a name `name` begins, only a nearer one is taken, so the first of equals stays; after
        // any other, an equally near one that `name` begins is taken too. None is nearer than none at
        // all, and a name of none is one `name` begins.
        if (counted === 0) {
            break;
        }
        most = begun ? counted - 1 : counted;
    }
    return found?.name;
}

/**
 * How many characters must be inserted, removed or replaced to make `one` into `other`: their
 * Levenshtein distance, in characters, each a code point. Case counts: `a` and `A` are one edit
 * apart.
 */
export function edits(one: string, other: string): number {
    const [left, right] = [characters(one), characters(other)];
    // No two texts are further apart than the longer is long.
    return Number(within(left, right, Math.max(left.length, right.length)));
}

/** The characters of `text`, each a code point, half a character read as U+FFFD. */
function characters(text: string): string[] {
    return Array.from(wellFormed(text));
}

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
export function within(
    one: readonly string[],
    other: readonly string[],
    most: number,
): number | undefined {
    if (Math.abs(one.length - other.length) > most) {
        return undefined;
    }
    // One row of the table, overwritten in place: before a cell is written it holds the value above
    // it. A cell further from the diagonal than `most` is never counted, and one that is read holds
    // more than `most`, which is all that is asked of it: the first column's `here` is more where the
    // band is past it, and a cell right of the band holds its column.
    const row = Array.from({ length: other.length + 1 }, (_, at) => at);
    for (const [above, left] of one.entries()) {
        const here = above + 1;
        const start = Math.max(here - most, 0);
        const end = Math.min(here + most, other.length);
        const first = Math.max(start, 1);
        let diagonal = Number(row[first - 1]);
        let before = here;
        row[0] = here;
        let least = before;
        for (let column = first; column <= end; column += 1) {
            const cell = Number(row[column]);
            const value = Math.min(
                diagonal + (left === other[column - 1] ? 0 : 1),
                before + 1,
                cell + 1,
            );
            diagonal = cell;
            before = value;
            row[column] = value;
            least = Math.min(least, value);
        }
        // No cell of a row is less than the least of the row before, so once every cell of one is
        // over the bound, so is the end.
        if (least > most) {
            return undefined;
        }
    }
    const counted = Number(row[other.length]);
    return counted <= most ? counted : undefined;
}
