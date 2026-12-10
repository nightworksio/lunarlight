// Text that only a credential is written as.

import { PRIVATE_KEY } from './block.ts';
import { RuleError } from './error.ts';
import { Pattern, taken } from './pattern.ts';
import type { Range } from './scan.ts';

/**
 * Text that only a credential is written as, as a pattern.
 *
 * The pattern is read within one line and never across a line break or a marker, over bytes. It
 * is what the Rust, PCRE and JavaScript engines read alike: no flags, no look-around, and classes
 * that are ASCII. Its first group is what is removed, so that what is around it stays readable;
 * without a group, all of the match is. One search takes time linear in the line, whatever the
 * pattern.
 */
export interface Shape {
    /** What a report calls it. */
    readonly name: string;
    readonly pattern: string;
    /**
     * A pattern that has to be found in what would be removed: the second look a pattern without
     * look-ahead cannot take. `Basic` and eight letters is a header in one line and
     * `Basic subscription` in the next.
     */
    readonly proof?: string | undefined;
}

/**
 * What a random value has and a word does not: a digit beside a letter, or capitals inside it
 * more than once. Once is how a product is spelled.
 */
export const RANDOM = '[0-9][A-Za-z]|[A-Za-z][0-9]|[a-z][A-Z].*[a-z][A-Z]';

/**
 * The shapes that ship, for a list that adds to them or leaves some out.
 *
 * Each is anchored on a prefix that only a credential carries, so an ordinary line is never
 * touched. Where the prefix is also written in prose or in a program's own names (`Basic`,
 * `sk_test_` at the end of `task_test_`), the proof is what tells a random value from a word.
 *
 * They read in linear time in every engine, also where PCRE and JavaScript go back to try another way
 * and Rust does not. A place where a search may start and fail reads no further than the next such
 * place: a value stops at what begins another, and a proof is asked only where a match begins.
 *
 * None of them has a word boundary in front. One would let a token through wherever it follows an
 * escape: in `token%3D…` and in a literal `\n…` the character before the token is a letter. Where a
 * token's own characters could begin another one, as in a run of `eyJ`, the escapes are named
 * instead.
 */
export const shapes: readonly Shape[] = [
    // The one shape that goes on past its line. This is where it begins.
    PRIVATE_KEY,
    // The header, as a line and as a pair in JSON or a dumped map. What follows the scheme goes
    // whatever it looks like.
    {
        name: 'authorization',
        pattern: String.raw`[Aa][Uu][Tt][Hh][Oo][Rr][Ii][Zz][Aa][Tt][Ii][Oo][Nn][\]\\"' \t]*[:=][>\[\\"' \t]*(?:[Bb][Ee][Aa][Rr][Ee][Rr]|[Bb][Aa][Ss][Ii][Cc])[ \t]+([^\x00-\x20"'\\]+)`,
    },
    // Without the header's name, `Basic` and `bearer` are English words and what follows is
    // usually another one.
    {
        name: 'scheme',
        pattern: String.raw`(?:[Bb][Ee][Aa][Rr][Ee][Rr]|[Bb][Aa][Ss][Ii][Cc])[ \t]+([A-Za-z0-9._~+/=|-]{8,})`,
        proof: RANDOM,
    },
    // A connection string carries its password in front of the host, which no key reaches. Up to
    // the last `@` of the authority, because that is the one every client splits on.
    {
        name: 'login',
        pattern: String.raw`://([^\x00-\x20/?#:@"<>]*:[^\x00-\x20/?#"<>]+)@`,
    },
    // What an OAuth client is given for a token, and what signs a link. Both are ordinary words
    // outside a query or a form, so one of its signs is asked for.
    {
        name: 'query',
        pattern: '[?&](?:[Cc]ode|[Ss]ig(?:nature)?)=([A-Za-z0-9._~%+/=*-]{16,})',
        proof: RANDOM,
    },
    {
        name: 'query',
        pattern: '(?:code|sig(?:nature)?)=([A-Za-z0-9._~%+/*-]{16,}=*)&',
        proof: RANDOM,
    },
    {
        name: 'netrc',
        pattern: String.raw`machine[ \t]+[^ \t]+[ \t]+login[ \t]+[^ \t]+[ \t]+password[ \t]+([^ \t"'\\]+)`,
    },
    // A JWT: a header of JSON, so `eyJ`, and either a payload and a signature, or the four parts of
    // an encrypted one, whose encrypted key is empty where the key was agreed beforehand. The longer
    // is tried first, so that no part of an encrypted one is left showing.
    {
        name: 'jwt',
        pattern: String.raw`(?:^|[^A-Za-z0-9_-]|\\[nrt]|%[0-9A-Fa-f]{2})(eyJ[A-Za-z0-9_-]{10,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+|[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}))`,
    },
    {
        name: 'github',
        pattern: 'gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}',
    },
    { name: 'gitlab', pattern: 'glpat-[A-Za-z0-9._-]{20,}' },
    {
        name: 'google',
        pattern: String.raw`ya29\.[A-Za-z0-9._-]{10,}|GOCSPX-[A-Za-z0-9_-]{10,}|AIza[A-Za-z0-9_-]{30,}`,
    },
    { name: 'slack', pattern: 'xox[abeoprs]-[A-Za-z0-9-]{10,}' },
    {
        name: 'stripe',
        pattern: '(?:[rs]k_(?:live|test)|whsec)_[A-Za-z0-9+/=]{10,}',
        proof: RANDOM,
    },
    {
        name: 'aws',
        pattern: 'A(?:KIA|SIA)[A-Z0-9]{16,}',
        proof: '^A(?:KIA|SIA)[A-Z]*[0-9]',
    },
    // A signed token of `lunarlight-token`'s form. Its first part, `llt1`, is there for scanners
    // to find, and every part after it is held to the form, so a dotted name that starts with it
    // is left alone.
    {
        name: 'lunarlight_token',
        pattern: String.raw`llt1\.[A-Za-z0-9_-]{1,64}\.[A-Za-z0-9_-]{1,64}\.(?:0|[1-9][0-9]{0,10})\.[1-9][0-9]{0,10}\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{0,171}\.[A-Za-z0-9_-]{43,86}`,
    },
];

/** A shape whose patterns were read. */
export class Compiled {
    readonly name: string;
    /** Whether what it finds may go on past its line. */
    readonly isBlock: boolean;
    readonly pattern: Pattern;
    readonly #proof: Pattern | undefined;

    /** @throws {@link RuleError} where a pattern cannot be read. */
    constructor({ name, pattern, proof }: Shape) {
        this.name = name;
        // Told by its pattern and not by being the one that ships: a copy of it that took the
        // first line of a key alone would leave the key.
        this.isBlock = pattern === PRIVATE_KEY.pattern;
        try {
            this.pattern = new Pattern(pattern);
            this.#proof = proof === undefined ? undefined : new Pattern(proof);
        } catch (error) {
            const reason = (error as SyntaxError).message;
            throw new RuleError(
                'pattern',
                `the pattern of the shape ${name} cannot be read: ${reason}`,
            );
        }
    }

    /**
     * Where in `line` there is something to remove.
     *
     * Each search goes on from where the last one ended, so together they are linear as long as
     * none looks further than it removes. No shape that ships does, and their tests count it.
     */
    *found(line: Uint8Array): Generator<Range> {
        let found = this.pattern.search(line);
        while (found) {
            const [start, end] = taken(found);
            if (end > start && this.#proof?.test(line.subarray(start, end)) !== false) {
                yield [start, end];
            }
            const next = Math.max(found.end, found.start + 1);
            found = this.pattern.search(line, next);
        }
    }
}
