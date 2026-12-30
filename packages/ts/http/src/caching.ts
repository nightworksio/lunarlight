// What an answer says of being kept: how long and by whom, in a `Cache-Control` (RFC 9111, section
// 5.2), written as the Rust crate's `caching` module writes it.

import { lower, trimmed } from '@nightworksio/lunarlight-shared';

/**
 * The most seconds a directive names, 2^31: what RFC 9111, section 1.2.2, has a cache read any more
 * as, and longer than anything is kept.
 */
export const MOST_CACHE_SECONDS = 2_147_483_648;

/** A directive that names no time. */
const WORDS = [
    'public',
    'private',
    'no-store',
    'no-cache',
    'no-transform',
    'must-revalidate',
    'proxy-revalidate',
    'must-understand',
    'immutable',
] as const;

/** A directive that names a time. */
const TIMES = ['max-age', 's-maxage', 'stale-while-revalidate', 'stale-if-error'] as const;

/**
 * One thing a `Cache-Control` tells a cache of an answer: its name, or its name and its whole
 * seconds, of which {@link MOST_CACHE_SECONDS} are written at most.
 */
export type CacheDirective =
    (typeof WORDS)[number] | readonly [name: (typeof TIMES)[number], seconds: number];

/** The names two directives that say opposite things have. */
const CONTRADICTIONS: readonly (readonly [string, string])[] = [
    ['public', 'private'],
    ['public', 'no-store'],
    ['private', 's-maxage'],
    ['private', 'proxy-revalidate'],
    ['no-store', 'max-age'],
    ['no-store', 's-maxage'],
    ['no-store', 'immutable'],
    ['no-store', 'stale-while-revalidate'],
    ['no-store', 'stale-if-error'],
    ['no-cache', 'immutable'],
    ['no-cache', 'stale-while-revalidate'],
    ['no-cache', 'stale-if-error'],
    ['must-revalidate', 'stale-while-revalidate'],
    ['must-revalidate', 'stale-if-error'],
];

/** What only a cache many share is told. */
const SHARED: ReadonlySet<string> = new Set(['public', 's-maxage', 'proxy-revalidate']);

/** Why directives are no {@link CacheControl}, by its name in every language. */
export type CacheControlFault = 'empty' | 'repeated' | 'contradiction';

/** Why directives are no {@link CacheControl}: there are none, one is given twice, or two contradict. */
export class CacheControlError extends Error {
    override readonly name = 'CacheControlError';
    readonly kind: CacheControlFault;

    /** @internal */
    constructor(kind: CacheControlFault, says: string) {
        super(says);
        this.kind = kind;
    }
}

/**
 * A `Cache-Control` of an answer: what it tells each cache on its way, each directive once and none
 * contradicting another. Its string is the header's value, its directives in the order they were
 * given.
 */
export class CacheControl {
    readonly #directives: readonly CacheDirective[];

    private constructor(directives: readonly CacheDirective[]) {
        this.#directives = directives;
    }

    /**
     * The answer's `directives`. It throws a {@link CacheControlError}: of `empty` where there are
     * none, of `repeated` where one is given twice, and of `contradiction` where two say opposite
     * things, such as `public` and `private`. A `no-store` beside a `must-understand` contradicts
     * nothing: a cache that understands the answer's status passes over it (RFC 9111, section
     * 5.2.2.3). A time that is no whole number of seconds is a `RangeError`.
     */
    static of(directives: readonly CacheDirective[]): CacheControl {
        const names = new Set<string>();
        const held: CacheDirective[] = [];
        for (const directive of directives) {
            const name = nameOf(directive);
            if (names.has(name)) {
                throw new CacheControlError('repeated', `a Cache-Control says \`${name}\` twice`);
            }
            names.add(name);
            held.push(typeof directive === 'string' ? directive : timed(directive));
        }
        if (held.length === 0) {
            throw new CacheControlError('empty', 'a Cache-Control holds a directive');
        }
        const lifted = names.has('must-understand');
        for (const [one, other] of CONTRADICTIONS) {
            const stands = !lifted || (one !== 'no-store' && other !== 'no-store');
            if (stands && names.has(one) && names.has(other)) {
                throw new CacheControlError(
                    'contradiction',
                    `a Cache-Control's \`${one}\` contradicts its \`${other}\``,
                );
            }
        }
        return new CacheControl(held);
    }

    /**
     * `private, no-store`: the answer is its one client's, and no cache keeps it. It is what an
     * answer to someone who signed in says unless its writer knows better.
     */
    static unkept(): CacheControl {
        return new CacheControl(['private', 'no-store']);
    }

    /**
     * The `Cache-Control` whose value is `text`, several lines of it joined with commas: what
     * {@link CacheControl.of} makes, with its names in any case and space around each directive.
     * Nothing where it is not one of those: a directive this package does not name, one said twice,
     * two that contradict or a `private` of some fields alone. Whoever has to know what a cache does
     * with it then takes it to say the least careful thing it could.
     */
    static read(text: string): CacheControl | undefined {
        const directives: CacheDirective[] = [];
        for (const member of text.split(',')) {
            const directive = read(trimmed(member, ' \t'));
            if (directive === undefined) {
                return undefined;
            }
            directives.push(directive);
        }
        try {
            return CacheControl.of(directives);
        } catch {
            return undefined;
        }
    }

    /** Its directives, in the order they were given. */
    directives(): readonly CacheDirective[] {
        return this.#directives;
    }

    /** Whether it holds the directive `name`, whatever time that names. */
    holds(name: string): boolean {
        return this.#directives.some((directive) => nameOf(directive) === name);
    }

    /**
     * The same, kept by no cache that several clients share: `private` first, and without what is
     * said to such a cache alone. It is what an answer that is one client's by what it carries, such
     * as a `Set-Cookie`, says whatever its writer said.
     */
    unshared(): CacheControl {
        return this.holds('private')
            ? this
            : new CacheControl([
                  'private',
                  ...this.#directives.filter((directive) => !SHARED.has(nameOf(directive))),
              ]);
    }

    toString(): string {
        return this.#directives
            .map((directive) => (typeof directive === 'string' ? directive : directive.join('=')))
            .join(', ');
    }
}

/** The name of `directive`. */
function nameOf(directive: CacheDirective): string {
    return typeof directive === 'string' ? directive : directive[0];
}

/** The directive of a time, held to the most seconds one names. */
function timed([name, seconds]: Exclude<CacheDirective, string>): CacheDirective {
    if (!Number.isInteger(seconds) || seconds < 0) {
        throw new RangeError('the time of a directive is a whole number of seconds');
    }
    return [name, Math.min(seconds, MOST_CACHE_SECONDS)];
}

/** The directive `text` writes, its name in any case, or nothing where it writes none. */
function read(text: string): CacheDirective | undefined {
    const written = /^([a-z-]+)(?:=(\d+))?$/.exec(lower(text));
    const name = written?.[1];
    const seconds = written?.[2];
    if (seconds === undefined) {
        return WORDS.find((word) => word === name);
    }
    const time = TIMES.find((held) => held === name);
    return time === undefined ? undefined : [time, Math.min(Number(seconds), MOST_CACHE_SECONDS)];
}
