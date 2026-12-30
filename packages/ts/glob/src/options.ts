// How long a glob may be, and how a glob is read.

import { counts } from '@nightworksio/lunarlight-shared';

/**
 * The most bytes of a glob that are read, unless the caller's {@link Limits} say otherwise: the
 * longest path Linux takes. A glob is written by a person, in a configuration, and one this long is
 * not naming paths any more.
 */
export const MOST_BYTES = 4096;

/**
 * The largest product of two globs' lengths, each in bytes and one more, that
 * {@link Glob.overlaps} works out, unless the caller's {@link Limits} say otherwise: that of two
 * globs of {@link MOST_BYTES} each, so that any two globs the reader's own limits take are
 * compared exactly.
 */
export const MOST_PRODUCT = 16_785_409;

/**
 * The most bytes a named slot takes of a path, unless the caller's {@link Limits} say otherwise:
 * the longest name most file systems give a file, as a slot is part of one segment. The predicate a
 * caller asks of a slot is asked of every text it may take, so the bound keeps that to a number for
 * each character of the path.
 */
export const MOST_SLOT = 255;

/**
 * How long a glob may be, how long two may be that are compared, and how much of a path a named
 * slot takes.
 *
 * Matching takes time in proportion to the glob's length times the path's, so the bound on a
 * glob's length is what bounds it: a caller whose globs are written by its own users, and longer
 * than a path can be, raises it. Comparing two globs takes time in proportion to the product of
 * their lengths, and memory in proportion to one of them, so it has a bound of its own, on that
 * product: past it, the two are said to overlap without being compared, the cautious answer for a
 * caller that keeps rules apart by it. Two globs read with different limits are held to the lower
 * bound of the two. A named slot takes no more than its own bound of a path, since the caller's
 * predicate is asked of each text the slot may take. Every count is of bytes of UTF-8, as in Rust.
 *
 * `new Limits()` gives the defaults, and each method that sets a bound answers new limits.
 */
export class Limits {
    readonly #bytes: number;
    readonly #product: number;
    readonly #slot: number;

    /** @throws {RangeError} where a bound is not a whole number, or is negative */
    constructor(
        bytes: number = MOST_BYTES,
        product: number = MOST_PRODUCT,
        slot: number = MOST_SLOT,
    ) {
        [this.#bytes, this.#product, this.#slot] = counts(bytes, product, slot);
    }

    /**
     * The same limits, reading a glob of at most `bytes` bytes.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): Limits {
        return new Limits(bytes, this.#product, this.#slot);
    }

    /**
     * The same limits, comparing two globs where the product of their lengths in bytes, each one
     * more, is at most `product`.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    product(product: number): Limits {
        return new Limits(this.#bytes, product, this.#slot);
    }

    /**
     * The same limits, a named slot taking at most `bytes` bytes of a path.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    slot(bytes: number): Limits {
        return new Limits(this.#bytes, this.#product, bytes);
    }

    /** The most bytes of a glob. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The largest product of two globs' lengths, each one more, that are compared. */
    mostProduct(): number {
        return this.#product;
    }

    /** The most bytes of a path a named slot takes. */
    mostSlot(): number {
        return this.#slot;
    }
}

/** @internal What a glob is read with, as {@link Options} hold it. */
export interface Settings {
    readonly deep: boolean;
    readonly confined: boolean;
    readonly segments: boolean;
    readonly classes: boolean;
    readonly questions: boolean;
    readonly strict: boolean;
    readonly escapes: boolean;
    readonly slots: boolean;
    readonly limits: Limits;
}

/** A path glob's settings. */
const PATHS: Settings = {
    deep: true,
    confined: false,
    segments: true,
    classes: false,
    questions: true,
    strict: false,
    escapes: false,
    slots: false,
    limits: new Limits(),
};

/**
 * How a glob is read. `new Options()` reads a path glob, whose `**` segment crosses directories
 * and which may name any path, and in which `[`, `\` and `{` stand for themselves. Each method
 * answers new options, so one set of them is safely shared.
 */
export class Options {
    // Set once, by the constructor or by `#with` on the options it has just made.
    #settings: Settings;

    constructor() {
        this.#settings = PATHS;
    }

    /**
     * Whether a segment that is `**` alone stands for any number of segments. Without it, `**` is a
     * `*` like any other run of stars, and a path matches only where it has as many segments as the
     * glob: what a pattern over a claim such as `org/repo` wants, where `org/*` must never take
     * `org/a/b`. On by default.
     */
    deep(deep: boolean): Options {
        return this.#with({ deep });
    }

    /**
     * Whether the glob is read over paths, parted into segments by `/`, or over a name, in which
     * `/` is a character like any other: a branch such as `review/1`, an environment, a version.
     * Over a name, `*`, `?` and a class take a `/`, `**` is a `*`, {@link Glob.base} is what the
     * glob spells before its first wildcard, and {@link Glob.depth} is `undefined`. On by default.
     */
    segments(segments: boolean): Options {
        return this.#with({ segments });
    }

    /**
     * Whether a class or a slot that is written wrongly is refused rather than read as a reader of
     * `fnmatch` reads it: a `[` its segment never closes, `[]` and `[!]` among them, is `unclosed`, and a
     * range whose end is below its start, which would hold nothing, is `backward`. Where slots
     * are read, a slot written with a form other than `word`, such as `{to:wrod}`, which would
     * stand for itself, is `unknown_form`. Each is a typo more often than a meaning. It says
     * nothing of classes or slots where they are not read. Off by default, so that a glob written
     * for `fnmatch` is read as `fnmatch` reads it.
     */
    strict(strict: boolean): Options {
        return this.#with({ strict });
    }

    /** How long a glob may be: `new Limits()` unless given. */
    limits(limits: Limits): Options {
        return this.#with({ limits });
    }

    /**
     * Whether the glob is kept below its root: it is refused where it names a path that leaves it,
     * as {@link staysBelow} says, and it matches no path that leaves it, whatever its wildcards
     * would take.
     */
    confined(confined: boolean): Options {
        return this.#with({ confined });
    }

    /**
     * Whether `[...]` is a class: any one character of a segment that is among its members, or,
     * where `!` or `^` opens it, any one that is not. A member is a character or a range such as
     * `a-z`; a `]` right after the opening, or after its `!` or `^`, is a member, and so is a `-`
     * first or last. A range is by Unicode scalar value, and one whose end is below its start holds
     * nothing, unless the glob is read strictly. Over paths, a class never takes a `/`, negated or
     * not, and ends within its segment: a `[` that its segment never closes stands for itself. Off
     * by default, so that a glob means the same to every reader that does not ask for classes.
     */
    classes(classes: boolean): Options {
        return this.#with({ classes });
    }

    /**
     * Whether `?` stands for any one character of a segment, or for itself: a glob over addresses,
     * in which `?` begins a query, or of a format whose one wildcard is `*`, such as GitHub's lists
     * of the actions a repository may run, has no such wildcard. On by default.
     */
    questions(questions: boolean): Options {
        return this.#with({ questions });
    }

    /**
     * Whether a `\` takes the character after it as itself, so that `\*` is a star and `\[` a
     * bracket, inside a class too. A `\` that ends its segment escapes nothing and stands for
     * itself: a `/` is always a separator. Off by default. A confined glob refuses every `\`, as a
     * path that stays below its root holds none.
     */
    escapes(escapes: boolean): Options {
        return this.#with({ escapes });
    }

    /**
     * Whether `{name}` is a named slot: any run of characters within one segment, as a `*` is, which
     * the caller names, so that a match says what it took by that name and a predicate the caller
     * gives is asked whether the slot may take it ({@link Glob.capturesWith}): a `{locale}` that
     * takes only a language the caller has, as in `lang/{locale}/*.php`.
     *
     * A name is one or more ASCII letters, digits and `_`, and a `{` that opens no such name and its
     * `}` stands for itself, so a choice such as `{a,b}` is never read. Two slots may have one name,
     * and each is asked of on its own. A slot takes at most {@link Limits.mostSlot} bytes. With
     * escapes, `\{` is a brace. Off by default.
     *
     * `{name:word}` is a word: the whole run of one or more characters up to white space, a `/`
     * over paths, or the end, never part of one, as a version in a title is, `{to:word}` in
     * `* to {to:word}`. Whether it may end where it does is told by the character after it alone,
     * so it costs what a `*` costs, however long the path: it is never asked of a predicate, and
     * takes any number of bytes.
     */
    slots(slots: boolean): Options {
        return this.#with({ slots });
    }

    /** @internal What a glob is read with. */
    settings(): Settings {
        return this.#settings;
    }

    /** These options, with `changed` changed. */
    #with(changed: Partial<Settings>): Options {
        const options = new Options();
        options.#settings = { ...this.#settings, ...changed };
        return options;
    }
}
