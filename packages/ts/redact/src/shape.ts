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
 * What parts two segments of a URL's path: `/`, and `/` as JSON may write it, `\/`, and as a URL
 * inside a query or a form writes it, `%2F`. PHP's `json_encode` escapes every `/` unless it is told
 * not to, so a URL in a log of JSON is written with the second.
 */
export const SLASH: string = String.raw`(?:/|\\/|%2[Ff])`;

/**
 * What stands before a token whose first characters may end a word: the start, an escape, `\n`,
 * `\r`, `\t`, JSON's `\u0022` or a percent-encoded byte, or a character a token is not written
 * with. The escapes are asked for first, as their last characters are a token's own, and it is the
 * rule the secret package asks before a JWT, but for the name a JWT may have glued in front.
 */
const BEFORE = String.raw`(?:^|\\(?:[nrt]|u[0-9A-Fa-f]{4})|%[0-9A-Fa-f]{2}|[^A-Za-z0-9_-])`;

/**
 * A segment of a URL's path, as RFC 3986's `pchar` writes one, but for the `'`, `(`, `)`, `,`, `;`
 * and `&` that end a URL in a sentence, a line of code or a query more often than they are in a
 * secret, and for `%2F`, which is a {@link SLASH}. A `%` with two other digits is part of it, so a
 * secret that is percent-encoded goes whole.
 */
export const SEGMENT = '(?:[A-Za-z0-9._~!$*+=:@-]|%(?:[013-9A-Fa-f][0-9A-Fa-f]|2[0-9A-Ea-e]))+';

/**
 * The characters of a prefix that a pattern reads as signs, written with a `\` before them so that
 * it reads each as itself. Every other character of a prefix means itself to every engine.
 */
export const ESCAPED: string = String.raw`\.+*?()|[]{}^$`;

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
    // A webhook that a URL is the credential of carries its secret in the path, where no key names
    // it. Each is anchored on the service's own host or its own form of path, and takes what only
    // that service puts there; a `/` is also found as JSON and a URL in a query write it.
    //
    // Slack's incoming webhooks, `hooks.slack.com/services/` and the workspace's and the app's ids,
    // and its workflows' and triggers' URLs, with one id more or one fewer, end in the secret. The
    // ids are left, so a log still says which workspace and which app it posted to.
    {
        name: 'slack_webhook',
        pattern: String.raw`hooks\.slack(?:-gov)?\.com${SLASH}(?:services|workflows|triggers)${SLASH}(?:[A-Za-z0-9]+${SLASH}){1,3}([A-Za-z0-9]{20,})`,
    },
    // Discord's webhooks, `discord.com/api/webhooks/` and the webhook's id, with or without a
    // version of the API, end in its token, and so does the URL an interaction is followed up at,
    // with the application's id and the interaction's token. The URL an interaction is answered at,
    // `interactions/`, the interaction's id and its token, is written so too, with `/callback`
    // after it. The id is left.
    {
        name: 'discord_webhook',
        pattern: String.raw`discord(?:app)?\.com${SLASH}api${SLASH}(?:v[0-9]+${SLASH})?(?:webhooks|interactions)${SLASH}[0-9]+${SLASH}([A-Za-z0-9._-]{20,})`,
    },
    // Microsoft Teams' incoming webhooks, on a tenant's host of `webhook.office.com`: `webhookb2/`,
    // the group's and the tenant's ids with an `@` between them, `IncomingWebhook/`, and then the
    // webhook's own id, its owner's and, in those made later, a signature. What follows
    // `IncomingWebhook/` goes; the group and the tenant are left.
    {
        name: 'teams_webhook',
        pattern: String.raw`\.webhook\.office\.com${SLASH}webhookb2${SLASH}[0-9A-Fa-f-]{36}(?:@|%40)[0-9A-Fa-f-]{36}${SLASH}IncomingWebhook${SLASH}([0-9A-Fa-f]{32}${SLASH}[0-9A-Fa-f-]{36}(?:${SLASH}[A-Za-z0-9_-]{20,})?)`,
    },
    // Telegram's Bot API is asked at `/bot` and the bot's token, the bot's id, `:` and thirty-five
    // characters, on Telegram's host and on a Bot API server a caller runs, so the token is taken by
    // its own form after `/bot` on any host. The id goes with it: the two are one token.
    {
        name: 'telegram_bot',
        pattern: `${SLASH}bot([0-9]+(?::|%3[Aa])[A-Za-z0-9_-]{30,})`,
    },
    // A key in a path, as a query writes it with `=` and a path with `/`: IFTTT's webhooks end in
    // `/with/key/` and the key, and other services put an API key or a token after a segment of that
    // name. `token` and `key` are words of a path too (`/oauth/token/revoke`), so the value is asked
    // to read as a random one.
    {
        name: 'path_key',
        pattern: `${SLASH}(?:key|api[_-]?[Kk]ey|token|access[_-]?token)${SLASH}([A-Za-z0-9._~-]{16,})`,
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
    // GitLab's tokens, by the prefixes its documentation of them names: of an agent, a CI/CD job
    // (the `CI_JOB_TOKEN` a pipeline carries), a deploy token, a feed, an incoming mail, an OAuth
    // application's secret, a personal or project access token, a pipeline trigger, a runner and a
    // service account.
    {
        name: 'gitlab',
        pattern: 'gl(?:agent|cbt|dt|ft|imt|oas|pat|ptt|rt|soat)-[A-Za-z0-9._-]{20,}',
    },
    // Atlassian's API tokens, `ATATT`, a digit and some 180 characters, and Bitbucket's app
    // passwords, `ATBB` and 32 or more.
    { name: 'atlassian', pattern: 'ATATT[0-9][A-Za-z0-9_=-]{40,}|ATBB[A-Za-z0-9]{24,}' },
    {
        name: 'google',
        pattern: String.raw`ya29\.[A-Za-z0-9._-]{10,}|GOCSPX-[A-Za-z0-9_-]{10,}|AIza[A-Za-z0-9_-]{30,}`,
    },
    // Slack's tokens, `xoxc-` and `xoxd-` of a browser's session among them, and `xapp-` for an
    // app's, whose first piece is a version: without it, `xapp-` and a word are the name of a
    // component.
    {
        name: 'slack',
        pattern: 'xox[abcdeoprs]-[A-Za-z0-9-]{10,}|xapp-[0-9]-[A-Za-z0-9-]{8,}',
    },
    // A Discord bot's token: the bot's id in Base64, which opens with `M`, `N` or `O` as the id's
    // first digit is written, a `.`, six characters of a time and a `.`, and the secret. It opens
    // as words do, so what is before it is asked for as before an OpenAI key, and it is told from a
    // dotted name by its proof.
    {
        name: 'discord_bot',
        pattern: String.raw`${BEFORE}([MNO][A-Za-z0-9_-]{23,25}\.[A-Za-z0-9_-]{6}\.[A-Za-z0-9_-]{27,})`,
        proof: RANDOM,
    },
    // Matrix's access tokens: Synapse's `syt_`, and the Matrix Authentication Service's `mat_`,
    // `mct_` and `mcr_` for an access, a compatibility and a refresh token. `mat_` ends `format_`,
    // so what is before it is asked for, and a name of words is told from a token by its proof.
    {
        name: 'matrix',
        pattern: String.raw`${BEFORE}((?:syt|mat|mct|mcr)_[A-Za-z0-9_]{20,})`,
        proof: RANDOM,
    },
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
        pattern: String.raw`${BEFORE}(sk-(?:(?:proj|admin|svcacct)-[A-Za-z0-9_-]{20,}|[A-Za-z0-9]{32,}))`,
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
    // DigitalOcean's tokens: `doo_v1_` of an OAuth application, `dop_v1_` of a person and `dor_v1_`
    // that refreshes one, each with 64 digits.
    { name: 'digitalocean', pattern: 'do[opr]_v1_[A-Za-z0-9]{64,}' },
    // Hugging Face's tokens: `hf_` and 34 letters. `hf_transfer` is a package of theirs.
    { name: 'huggingface', pattern: 'hf_[A-Za-z0-9]{34,}' },
    // PyPI's tokens: `pypi-` and a macaroon in base64url, whose first bytes, `AgEI`, are those of its
    // version and of the length of the index's name.
    { name: 'pypi', pattern: 'pypi-AgEI[A-Za-z0-9_-]{61,}' },
    // An IBAN, electronically or in groups of four, as ISO 13616 writes one, and what is glued to its
    // end, so that its checksum can tell whether it goes on past its length. What is before it is
    // asked for as before a JWT, but that a `-` or a `_` may stand there: a code inside a longer
    // one is none.
    {
        name: 'iban',
        pattern: String.raw`(?:^|\\(?:[nrt]|u[0-9A-Fa-f]{4})|%[0-9A-Fa-f]{2}|[^A-Za-z0-9])([A-Z]{2}[0-9]{2}(?:[A-Za-z0-9]{11,30}|(?: [A-Za-z0-9]{4}){2,7}(?: [A-Za-z0-9]{1,4})?)[A-Za-z0-9]*)`,
        checksum: 'iban',
    },
    // A Dutch citizen service number: a number on its own, which the checksum holds to nine digits. A
    // number glued to a letter, or to a `.` or a `,` that makes it part of an amount, is taken whole
    // and is no BSN, and so is one after a `-` or a `_`, which is part of a name. An escape before it
    // is asked for first, as `%20` is followed by digits.
    {
        name: 'bsn',
        pattern: String.raw`(?:^|%[0-9A-Fa-f]{2}|\\(?:[nrt]|u[0-9A-Fa-f]{4})|[^A-Za-z0-9.,_-])([0-9][A-Za-z0-9]*(?:[.,][A-Za-z0-9]+)*)`,
        checksum: 'bsn',
    },
];

/**
 * The shape `name`: the segment of a URL's path that follows `prefix`, for a secret the caller knows
 * the place of and not the value, such as the token of a link that resets a password,
 * `/password/reset/`, or the key a service of its own is asked with.
 *
 * The segment begins right after the prefix and is the run of letters, digits and signs of a path's
 * segment that follows it, so it ends at the next `/`, `?`, `#`, space or quote: `/hooks/` names the
 * segment after `/hooks`, and `/bot` what follows `bot` in a segment that begins with it. A `/` of
 * the prefix is also found as JSON and a URL in a query write it, `\/` and `%2F`, as the shapes
 * that ship find theirs. The prefix is matched as it is written, case and all, with no boundary
 * before it: only one that begins with `/` is never found inside a longer segment, as `/hooks/` is
 * not in `/webhooks/`, while `bots.example/bot` is found in `evilbots.example/bot`, which takes
 * more than was named and never less.
 *
 * What follows the prefix goes whatever it reads as: the caller named the place, and a value there
 * that reads as a word is still the value.
 *
 * @throws {@link RuleError} of kind `pattern` where `prefix` is empty, or holds a space, a control or
 * a character past ASCII, which no URL writes as it is. One too long to read as a pattern is refused
 * as a pattern is, when a redactor is made with it.
 */
export function segmentAfter(name: string, prefix: string): Shape {
    if (!/^[!-~]+$/u.test(prefix)) {
        throw new RuleError(
            'pattern',
            `the pattern of the shape ${name} cannot be read: a prefix is one printable ASCII character or more, and no space`,
        );
    }
    const written = Array.from(prefix, (character) => {
        if (character === '/') {
            return SLASH;
        }
        return ESCAPED.includes(character) ? `\\${character}` : character;
    });
    return { name, pattern: `${written.join('')}(${SEGMENT})` };
}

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
