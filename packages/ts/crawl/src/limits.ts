// How much of a robots.txt and of a sitemap is read, and how much work a question of a robots.txt
// may cost.

import { counts } from '@nightworksio/lunarlight-bytes';

/** 512 000 bytes of a robots.txt: the 500 KiB below which RFC 9309 lets no crawler stop reading. */
export const MOST_BYTES = 512_000;

/** 10 000 rules of a robots.txt, more than any site writes by hand. */
export const MOST_RULES = 10_000;

/** 2048 bytes of a rule, once it is percent-encoded: as long as an address a browser takes. */
export const MOST_RULE_BYTES = 2048;

/** 16 wildcards in a rule, where a real rule has one or two. */
export const MOST_WILDCARDS = 16;

/** 4096 bytes of a path asked about, once it is percent-encoded. */
export const MOST_PATH_BYTES = 4096;

/**
 * 1 000 000 steps of one question, which a file of thousands of rules never comes near and which a
 * hostile file spends in a few milliseconds.
 */
export const MOST_STEPS = 1_000_000;

/** The most bytes of a sitemap, as the sitemap protocol has it: 50 MiB, uncompressed. */
export const MOST_SITEMAP_BYTES = 52_428_800;

/** The most entries of a sitemap, as the sitemap protocol has it. */
export const MOST_ENTRIES = 50_000;

/** The bounds of `Limits`, in the order its constructor takes them. */
type Bounds = [
    bytes: number,
    rules: number,
    ruleBytes: number,
    wildcards: number,
    pathBytes: number,
    steps: number,
    sitemapBytes: number,
    entries: number,
];

/**
 * How much of a robots.txt and of a sitemap is read, and how much work one question of a robots.txt
 * may cost.
 *
 * Both files are written by the site a crawler visits, which may be the site that least wants it to
 * come, so each is read as a stranger's text. A robots.txt is read within its bytes, and every rule
 * in it is held to a length and a number of wildcards as it is read; a question is held to a length
 * of path and a number of steps. A rule past its bounds is not read, and `Robots.skipped` counts
 * it. A path past its bound, or a question that spends its steps, is answered as disallowed: a file
 * that cannot be read to the end of a question is a file that has not said yes. A sitemap past its
 * bytes or its entries is refused whole. Every count of bytes is of UTF-8, as in Rust.
 *
 * `new Limits()` gives the defaults, and each method that sets a bound answers new limits.
 */
export class Limits {
    readonly #bounds: Readonly<Bounds>;

    /** @throws {RangeError} where a bound is not a whole number, or is negative */
    constructor(
        bytes: number = MOST_BYTES,
        rules: number = MOST_RULES,
        ruleBytes: number = MOST_RULE_BYTES,
        wildcards: number = MOST_WILDCARDS,
        pathBytes: number = MOST_PATH_BYTES,
        steps: number = MOST_STEPS,
        sitemapBytes: number = MOST_SITEMAP_BYTES,
        entries: number = MOST_ENTRIES,
    ) {
        this.#bounds = counts(
            bytes,
            rules,
            ruleBytes,
            wildcards,
            pathBytes,
            steps,
            sitemapBytes,
            entries,
        );
    }

    /**
     * The same limits, reading at most `bytes` of a robots.txt, its byte order mark left out. The
     * lines past them are not read, nor the line they cut.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): Limits {
        return this.#with(0, bytes);
    }

    /**
     * The same limits, reading at most `rules` rules of a robots.txt, those of every group
     * together.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    rules(rules: number): Limits {
        return this.#with(1, rules);
    }

    /**
     * The same limits, reading a rule only where its pattern is at most `bytes` long, once it is
     * percent-encoded as it is matched.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    ruleBytes(bytes: number): Limits {
        return this.#with(2, bytes);
    }

    /**
     * The same limits, reading a rule only where it has at most `wildcards` of `*`.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    wildcards(wildcards: number): Limits {
        return this.#with(3, wildcards);
    }

    /**
     * The same limits, answering of a path only where it is at most `bytes` long, once it is
     * percent-encoded as it is matched.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    pathBytes(bytes: number): Limits {
        return this.#with(4, bytes);
    }

    /**
     * The same limits, letting one question of a robots.txt take at most `steps` steps of its
     * matcher.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    steps(steps: number): Limits {
        return this.#with(5, steps);
    }

    /**
     * The same limits, reading at most `bytes` of a sitemap.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    sitemapBytes(bytes: number): Limits {
        return this.#with(6, bytes);
    }

    /**
     * The same limits, reading at most `entries` entries of a sitemap: its `url`s, or the
     * `sitemap`s of an index.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    entries(entries: number): Limits {
        return this.#with(7, entries);
    }

    /** The most bytes of a robots.txt that are read. */
    mostBytes(): number {
        return this.#bounds[0];
    }

    /** The most rules of a robots.txt that are read. */
    mostRules(): number {
        return this.#bounds[1];
    }

    /** The most bytes of a rule that is read. */
    mostRuleBytes(): number {
        return this.#bounds[2];
    }

    /** The most wildcards of a rule that is read. */
    mostWildcards(): number {
        return this.#bounds[3];
    }

    /** The most bytes of a path that is answered. */
    mostPathBytes(): number {
        return this.#bounds[4];
    }

    /** The most steps of one question. */
    mostSteps(): number {
        return this.#bounds[5];
    }

    /** The most bytes of a sitemap that are read. */
    mostSitemapBytes(): number {
        return this.#bounds[6];
    }

    /** The most entries of a sitemap that are read. */
    mostEntries(): number {
        return this.#bounds[7];
    }

    /** These limits, with the bound at `at` set to `bound`. */
    #with(at: number, bound: number): Limits {
        const bounds: Bounds = [...this.#bounds];
        bounds[at] = bound;
        return new Limits(...bounds);
    }
}
