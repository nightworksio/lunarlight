// Text that only a credential is written as.

import { JWT } from '@nightworksio/lunarlight-secret';

import { PRIVATE_KEY } from './block.ts';
import { type Checksum, kept } from './checksum.ts';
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
    /**
     * A sum what would be removed has to start with a value that holds to, and that value is what is
     * removed: the look no pattern can take. A number of nine digits is a BSN where its 11-test
     * holds, and an amount where it does not. A proof, where there is one too, is asked of the value.
     */
    readonly checksum?: Checksum | undefined;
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
 * `sk_test_` at the end of `task_test_`), the proof is what tells a random value from a word. An IBAN
 * and a BSN have no prefix: what is found is a code or a number of the right length, and the checksum
 * is what tells one from an order number.
 *
 * Where a vendor documents a checksum in its tokens, as npm and Cloudflare do, it is not checked: the
 * prefix and the length are specific enough, and a sum whose alphabet is not published could only let
 * a real token through.
 *
 * They read in linear time in every engine, also where PCRE and JavaScript go back to try another way
 * and Rust does not. A place where a search may start and fail reads no further than the next such
 * place: a value stops at what begins another, and a proof is asked only where a match begins.
 *
 * None of them has a word boundary in front. One would let a token through wherever it follows an
 * escape: in `token%3D…` and in a literal `\n…` the character before the token is a letter. Where a
 * token's own characters could begin another one, as in a run of `eyJ`, or a prefix ends a word, as
 * `sk-` ends `task-`, the escapes are named instead.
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
    // A JWT, by the one rule every reader of one holds to, which the secret package keeps and says
    // the reasons for.
    { name: 'jwt', pattern: JWT },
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
    // Anthropic's keys: `sk-ant-`, the kind and version of the key (`api03`, `admin01`, `oat01`),
    // and the key. Its documentation writes those three, at
    // https://platform.claude.com/docs/en/manage-claude/admin-api-keys and the pages of API keys and
    // OAuth; the pattern takes any kind, so a new one is taken too.
    { name: 'anthropic', pattern: 'sk-ant-[a-z]{2,8}[0-9]{2}-[A-Za-z0-9_-]{20,}' },
    // OpenAI's keys: `sk-proj-` for a project, `sk-admin-` for the Admin API and `sk-svcacct-` for a
    // service account, as its API reference at https://developers.openai.com/api/reference writes the
    // first two, and `sk-` and letters and digits for a user's key of the older kind, which other
    // services issue in the same form. `sk-` ends `task-`, `desk-` and `risk-`, so what is before it
    // is asked for, and a name of words such as `sk-admin-panel-component` is told from a key by its
    // proof.
    {
        name: 'openai',
        pattern: String.raw`(?:^|[^A-Za-z0-9_-]|\\[nrt]|%[0-9A-Fa-f]{2})(sk-(?:(?:proj|admin|svcacct)-[A-Za-z0-9_-]{20,}|[A-Za-z0-9]{32,}))`,
        proof: RANDOM,
    },
    // Linear's personal API keys, `lin_api_`, and its OAuth access tokens, `lin_oauth_`, each followed
    // by forty letters and digits or more: the two kinds Linear has GitHub's secret scanning look for.
    { name: 'linear', pattern: 'lin_(?:api|oauth)_[A-Za-z0-9]{40,}' },
    // npm's access tokens: `npm_` and 36 letters and digits, of which the last six are a CRC32 of the
    // rest in Base62, as GitHub's changelog of 2021-09-23 says.
    { name: 'npm', pattern: 'npm_[A-Za-z0-9]{36,}' },
    // Shopify's tokens: `shpat_` for an access token, `shppa_` for a delegated one and `shprt_` for a
    // refresh token, as https://shopify.dev/docs/apps/build/authentication-authorization/access-tokens
    // writes them, and `shpca_` and `shpss_` for a custom app's token and an app's shared secret; each
    // with 32 characters.
    { name: 'shopify', pattern: 'shp(?:at|ca|pa|rt|ss)_[A-Za-z0-9]{32,}' },
    // SendGrid's API keys: `SG.`, the key's id, `.` and its secret, 22 and 43 characters long. Twilio's
    // documentation of them says a key may be longer than its 69 characters, so the parts are as long
    // as they come.
    { name: 'sendgrid', pattern: String.raw`SG\.[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{40,}` },
    // Cloudflare's keys and tokens: `cfk_` for a global API key, `cfut_` for a user's token and `cfat_`
    // for an account's, each forty characters and a checksum, and `cfoat_` for the OAuth token
    // Wrangler is given, as https://developers.cloudflare.com/fundamentals/api/get-started/token-formats/
    // writes them. Those made before the prefixes are forty characters with nothing to tell them by.
    {
        name: 'cloudflare',
        pattern: 'cf(?:k|ut|at)_[A-Za-z0-9_-]{40,}|cfoat_[A-Za-z0-9._-]{20,}',
    },
    // A signed token of `lunarlight-token`'s form. Its first part, `llt1`, is there for scanners
    // to find, and every part after it is held to the form, so a dotted name that starts with it
    // is left alone.
    {
        name: 'lunarlight_token',
        pattern: String.raw`llt1\.[A-Za-z0-9_-]{1,64}\.[A-Za-z0-9_-]{1,64}\.(?:0|[1-9][0-9]{0,10})\.[1-9][0-9]{0,10}\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{0,171}\.[A-Za-z0-9_-]{43,86}`,
    },
    // An IBAN, electronically or in groups of four, as ISO 13616 writes one, and what is glued to its
    // end, so that its checksum can tell whether it goes on past its length. What is before it is
    // asked for as before a JWT: a code inside a longer one is none.
    {
        name: 'iban',
        pattern: String.raw`(?:^|[^A-Za-z0-9]|\\[nrt]|%[0-9A-Fa-f]{2})([A-Z]{2}[0-9]{2}(?:[A-Za-z0-9]{11,30}|(?: [A-Za-z0-9]{4}){2,7}(?: [A-Za-z0-9]{1,4})?)[A-Za-z0-9]*)`,
        checksum: 'iban',
    },
    // A Dutch citizen service number: a number on its own, which the checksum holds to nine digits. A
    // number glued to a letter, or to a `.` or a `,` that makes it part of an amount, is taken whole
    // and is no BSN, and so is one after a `-` or a `_`, which is part of a name. An escape before it
    // is asked for first, as `%20` is followed by digits.
    {
        name: 'bsn',
        pattern: String.raw`(?:^|%[0-9A-Fa-f]{2}|\\[nrt]|[^A-Za-z0-9.,_-])([0-9][A-Za-z0-9]*(?:[.,][A-Za-z0-9]+)*)`,
        checksum: 'bsn',
    },
];

/** A shape whose patterns were read. */
export class Compiled {
    readonly name: string;
    /** Whether what it finds may go on past its line. */
    readonly isBlock: boolean;
    readonly pattern: Pattern;
    readonly #proof: Pattern | undefined;
    readonly #checksum: Checksum | undefined;

    /** @throws {@link RuleError} where a pattern cannot be read. */
    constructor({ name, pattern, proof, checksum }: Shape) {
        this.name = name;
        this.#checksum = checksum;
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
            const [start, whole] = taken(found);
            const length =
                this.#checksum === undefined
                    ? whole - start
                    : kept(this.#checksum, line.subarray(start, whole));
            const end = start + (length ?? 0);
            if (end > start && this.#proof?.test(line.subarray(start, end)) !== false) {
                yield [start, end];
            }
            const next = Math.max(found.end, found.start + 1);
            found = this.pattern.search(line, next);
        }
    }
}
