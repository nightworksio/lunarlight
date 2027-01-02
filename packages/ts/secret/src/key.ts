// What tells a key from a name where it stands in a path, by its letters alone. A key is drawn at
// random, and a name is written by somebody: a title, a slug, a date and a version are made of words
// and numbers, parted by what parts words. So a text is read piece by piece, and what is a word or a
// number says nothing of a key.

import { smallest } from '@nightworksio/lunarlight-shared';

/**
 * The shortest run that reads as a key where it stands as a path segment of its own: longer than
 * any word or version a path is built from, and shorter than the keys services put there.
 */
export const KEY_LENGTH = 20;

/**
 * The most characters of a piece that says nothing of what it stands in: `Q4`, `v2` and `3D` are in
 * titles, and a key is cut as short. The words of a name are as long on the average at the least.
 */
const SHORT = 3;

/** The most digits of a number that ends words written together, `getUserById2`. */
const MOST_NUMBER = 4;

/** The length of a commit's hash. */
const COMMIT = 40;

/** What parts the pieces of a name or of a key. */
const JOINTS = '_:.=+-';

/** What the rule goes by, as the crate's tables name it. */
export const KEY_PIECES: Readonly<Record<string, number | string>> = {
    COMMIT,
    JOINTS,
    MOST_NUMBER,
    SHORT,
};

/**
 * What follows the opening of a vendor's key: what tells a key from a name in a path, and the shape
 * the redact package takes the vendor's keys out of a text by. The two read one table.
 */
export interface KeyPrefix {
    /** Whose keys open so: the name of the shape the redact package takes them by. */
    readonly vendor: string;
    /** The characters beside letters and digits it may hold, a `-` last. */
    readonly joints: string;
    /** How many characters it has at the least. */
    readonly least: number;
    /**
     * What follows, as a pattern, where the vendor writes more than a run of letters, digits and
     * joints. Without it, what follows is that run, after a kind and a version where the prefix is
     * one of {@link KEY_KINDED}.
     */
    readonly follows?: string;
}

/** What follows a prefix of Stripe's: base64, whose `/` parts the segment of a path. */
const BASE64 = '[A-Za-z0-9+/=]{10,}';

/** What follows a prefix of AWS's: capitals and digits. */
const CAPITALS = '[A-Z0-9]{16,}';

/**
 * What the keys of a vendor open with, and what follows: that makes a key of it, though it reads as
 * words. Fewer characters are the rest of a name, as in `hf_transfer`. The crate says where each is
 * from. They stand in the order of their bytes.
 */
export const KEY_PREFIXES: Readonly<Record<string, KeyPrefix>> = {
    AIza: { vendor: 'google', joints: '_-', least: 30 },
    AKIA: { vendor: 'aws', joints: '', least: 16, follows: CAPITALS },
    ASIA: { vendor: 'aws', joints: '', least: 16, follows: CAPITALS },
    ATATT: {
        vendor: 'atlassian',
        joints: '_=-',
        least: 41,
        follows: '[0-9][A-Za-z0-9_=-]{40,}',
    },
    ATBB: { vendor: 'atlassian', joints: '', least: 24 },
    'GOCSPX-': { vendor: 'google', joints: '_-', least: 10 },
    'SG.': {
        vendor: 'sendgrid',
        joints: '._-',
        least: 61,
        follows: String.raw`[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{40,}`,
    },
    cfat_: { vendor: 'cloudflare', joints: '_-', least: 40 },
    cfk_: { vendor: 'cloudflare', joints: '_-', least: 40 },
    cfoat_: { vendor: 'cloudflare', joints: '._-', least: 20 },
    cfut_: { vendor: 'cloudflare', joints: '_-', least: 40 },
    doo_v1_: { vendor: 'digitalocean', joints: '', least: 64 },
    dop_v1_: { vendor: 'digitalocean', joints: '', least: 64 },
    dor_v1_: { vendor: 'digitalocean', joints: '', least: 64 },
    gho_: { vendor: 'github', joints: '', least: 20 },
    ghp_: { vendor: 'github', joints: '', least: 20 },
    ghr_: { vendor: 'github', joints: '', least: 20 },
    ghs_: { vendor: 'github', joints: '', least: 20 },
    ghu_: { vendor: 'github', joints: '', least: 20 },
    github_pat_: { vendor: 'github', joints: '_', least: 20 },
    'glagent-': { vendor: 'gitlab', joints: '._-', least: 20 },
    'glcbt-': { vendor: 'gitlab', joints: '._-', least: 20 },
    'gldt-': { vendor: 'gitlab', joints: '._-', least: 20 },
    'glft-': { vendor: 'gitlab', joints: '._-', least: 20 },
    'glimt-': { vendor: 'gitlab', joints: '._-', least: 20 },
    'gloas-': { vendor: 'gitlab', joints: '._-', least: 20 },
    'glpat-': { vendor: 'gitlab', joints: '._-', least: 20 },
    'glptt-': { vendor: 'gitlab', joints: '._-', least: 20 },
    'glrt-': { vendor: 'gitlab', joints: '._-', least: 20 },
    'glsoat-': { vendor: 'gitlab', joints: '._-', least: 20 },
    hf_: { vendor: 'huggingface', joints: '', least: 34 },
    lin_api_: { vendor: 'linear', joints: '', least: 40 },
    lin_oauth_: { vendor: 'linear', joints: '', least: 40 },
    mat_: { vendor: 'matrix', joints: '_', least: 20 },
    mcr_: { vendor: 'matrix', joints: '_', least: 20 },
    mct_: { vendor: 'matrix', joints: '_', least: 20 },
    npm_: { vendor: 'npm', joints: '', least: 36 },
    'pypi-AgEI': { vendor: 'pypi', joints: '_-', least: 61 },
    rk_live_: { vendor: 'stripe', joints: '', least: 10, follows: BASE64 },
    rk_test_: { vendor: 'stripe', joints: '', least: 10, follows: BASE64 },
    shpat_: { vendor: 'shopify', joints: '', least: 32 },
    shpca_: { vendor: 'shopify', joints: '', least: 32 },
    shppa_: { vendor: 'shopify', joints: '', least: 32 },
    shprt_: { vendor: 'shopify', joints: '', least: 32 },
    shpss_: { vendor: 'shopify', joints: '', least: 32 },
    'sk-': { vendor: 'openai', joints: '', least: 32 },
    'sk-admin-': { vendor: 'openai', joints: '_-', least: 20 },
    'sk-ant-': { vendor: 'anthropic', joints: '_-', least: 20 },
    'sk-proj-': { vendor: 'openai', joints: '_-', least: 20 },
    'sk-svcacct-': { vendor: 'openai', joints: '_-', least: 20 },
    sk_live_: { vendor: 'stripe', joints: '', least: 10, follows: BASE64 },
    sk_test_: { vendor: 'stripe', joints: '', least: 10, follows: BASE64 },
    syt_: { vendor: 'matrix', joints: '_', least: 20 },
    whsec_: { vendor: 'stripe', joints: '+=', least: 10, follows: BASE64 },
    'xapp-': {
        vendor: 'slack',
        joints: '-',
        least: 10,
        follows: '[0-9]-[A-Za-z0-9-]{8,}',
    },
    'xoxa-': { vendor: 'slack', joints: '-', least: 10 },
    'xoxb-': { vendor: 'slack', joints: '-', least: 10 },
    'xoxc-': { vendor: 'slack', joints: '-', least: 10 },
    'xoxd-': { vendor: 'slack', joints: '-', least: 10 },
    'xoxe-': { vendor: 'slack', joints: '-', least: 10 },
    'xoxo-': { vendor: 'slack', joints: '-', least: 10 },
    'xoxp-': { vendor: 'slack', joints: '-', least: 10 },
    'xoxr-': { vendor: 'slack', joints: '-', least: 10 },
    'xoxs-': { vendor: 'slack', joints: '-', least: 10 },
    'ya29.': { vendor: 'google', joints: '._-', least: 10 },
};

/**
 * Those of {@link KEY_PREFIXES} after which a key says its kind and version, `api03-`, before what is
 * counted. Without them, `sk-ant-` opens a slug.
 */
export const KEY_KINDED: readonly string[] = ['sk-ant-'];

/** What a key of a prefix of {@link KEY_KINDED} says before what is counted. */
const KIND = '[a-z]{2,8}[0-9]{2}-';

/**
 * The characters of a prefix that a pattern reads as signs, written with a `\` before them so that
 * it reads each as itself. Every other character of a prefix means itself to every engine.
 */
export const ESCAPED: string = String.raw`\.+*?()|[]{}^$`;

/**
 * The pattern the keys of `vendor` are written in, as every engine reads alike: each of its prefixes
 * of {@link KEY_PREFIXES} and what follows it. The prefixes followed alike are read together, and
 * what they open with alike is read once, so a search tries one letter at each place it may start.
 * `undefined` where the table holds no key of `vendor`. No two of a vendor's keys open at one place,
 * so which is tried first changes nothing.
 */
export function keyPattern(vendor: string): string | undefined {
    const alike = new Map<string, string[]>();
    for (const [prefix, key] of Object.entries(KEY_PREFIXES)) {
        if (key.vendor === vendor) {
            const follows = restOf(prefix, key);
            alike.set(follows, [...(alike.get(follows) ?? []), prefix]);
        }
    }
    const patterns = [...alike].map(([follows, prefixes]) => `${grouped(prefixes)}${follows}`);
    return patterns.length > 0 ? patterns.join('|') : undefined;
}

/** What follows `prefix`, as a pattern. */
function restOf(prefix: string, { joints, least, follows }: KeyPrefix): string {
    const kind = KEY_KINDED.includes(prefix) ? KIND : '';
    return follows ?? `${kind}[A-Za-z0-9${joints}]{${String(least)},}`;
}

/** `prefixes`, in the order of their bytes and none twice, as a pattern that can stand before another. */
function grouped(prefixes: readonly string[]): string {
    const [pattern, several] = either(prefixes);
    return several ? `(?:${pattern})` : pattern;
}

/**
 * `prefixes`, in the order of their bytes and none twice, as a pattern that reads what they open
 * with alike once, and whether it is of several alternatives.
 */
export function either(prefixes: readonly string[]): readonly [string, boolean] {
    const [first, ...others] = prefixes;
    if (first === undefined) {
        return ['', false];
    }
    const last = others.at(-1);
    if (last === undefined) {
        return [literal(first), false];
    }
    // As they stand in the order of their bytes, what the first and the last open with alike opens
    // each between them, and as none is there twice, the last is apart from the first somewhere.
    const common = Array.from(last).findIndex((character, at) => character !== first[at]);
    if (common > 0) {
        const rests = prefixes.map((prefix) => prefix.slice(common));
        return [`${literal(first.slice(0, common))}${grouped(rests)}`, false];
    }
    // As they stand in the order of their bytes, those that open with one character stand together,
    // and as no character opens them all, there are two runs of them or more.
    const parts: string[][] = [];
    for (const prefix of prefixes) {
        const last = parts.at(-1);
        if (last !== undefined && last[0]?.[0] === prefix[0]) {
            last.push(prefix);
        } else {
            parts.push([prefix]);
        }
    }
    return [parts.map((alike) => either(alike)[0]).join('|'), true];
}

/** `prefix` as a pattern that reads it as written: with a `\` before each of its {@link ESCAPED}. */
export function literal(prefix: string): string {
    return Array.from(prefix)
        .map((character) => (ESCAPED.includes(character) ? `\\${character}` : character))
        .join('');
}

/** A word that opens so. Of a pattern's own characters, the prefixes hold a `.` alone. */
const PREFIXED = new RegExp(
    `(?<![A-Za-z0-9])(?:${Object.entries(KEY_PREFIXES)
        .map(
            ([prefix, { joints, least }]) =>
                `${prefix.replace('.', '[.]')}${KEY_KINDED.includes(prefix) ? '[a-z]{2,8}[0-9]{2}-' : ''}[A-Za-z0-9${joints}]{${String(least)}}`,
        )
        .join('|')})`,
);

/** A run of a text: letters and digits, and what joins them. */
const RUN = new RegExp(`[A-Za-z0-9${JOINTS}]+`, 'g');

const JOINT = new RegExp(`[${JOINTS}]`);

/**
 * Whether `text` reads as a key rather than as a name: it opens a word with what a vendor's keys open
 * with, or a run of ASCII letters and digits in it, with `-`, `_`, `:`, `.`, `=` and `+` between
 * them, is drawn at random, or all its runs together are. Another character, a `!` or an `é`,
 * percent-encoded or not, ends a run, and hides none.
 *
 * `afterACommitWord` is whether forty hexadecimal digits in it are a commit's hash.
 */
export function readsAsKey(text: string, afterACommitWord = false): boolean {
    return isLongEnough(text) && holdsAKey(text, afterACommitWord);
}

/** The fewest characters of a text that reads as a key: of the shortest key a prefix opens, or of a run. */
const SHORTEST = smallest(
    Object.entries(KEY_PREFIXES).map(([prefix, { least }]) => prefix.length + least),
    KEY_LENGTH,
);

/**
 * A run of ASCII letters and digits that is as long as a key and holds both: what a strict reading
 * takes for one, whoever wrote it. It is read from its start alone, so a long word is read once, and
 * the rest of it as a class repeated at will, which takes no stack however long it is.
 */
const LONG_RUN = new RegExp(
    String.raw`(?<![A-Za-z0-9])(?=[A-Za-z]*\d)(?=\d*[A-Za-z])[A-Za-z0-9]{${String(KEY_LENGTH)}}[A-Za-z0-9]*`,
    'g',
);

/** `text` with `marker` in place of each such run. */
export function withoutRuns(text: string, marker: string): string {
    return text.replace(LONG_RUN, () => marker);
}

/** Whether `text` holds such a run. */
export function holdsARun(text: string): boolean {
    return text.search(LONG_RUN) !== -1;
}

/** Whether `text` is, whole, written as a commit's hash is. */
export function isACommit(text: string): boolean {
    return text.length === COMMIT && /^[0-9a-f]*$/.test(text);
}

/** Whether `text` has the length of a key: most segments are a word or two, and are let go by it. */
export function isLongEnough(text: string): boolean {
    return text.length >= SHORTEST;
}

/** {@link readsAsKey}, of a text that is long enough. */
function holdsAKey(text: string, afterACommitWord: boolean): boolean {
    // An escape of a byte past ASCII is a part of a letter, as in `Universit%C3%A9`, and its digits
    // are none of the text's.
    const parted = text.replace(/%[89A-F][0-9A-F]/gi, ' ');
    return PREFIXED.test(parted) || (isMixed(parted) && holdsADrawnRun(parted, afterACommitWord));
}

/**
 * Whether `text` holds two kinds of characters or three, of digits, capitals and small letters: of
 * one kind, each piece of it is a word or a number.
 */
export function isMixed(text: string): boolean {
    return [/\d/, /[A-Z]/, /[a-z]/].filter((kind) => kind.test(text)).length > 1;
}

/** Whether a run of `text` is drawn at random, or all its runs together are. */
function holdsADrawnRun(text: string, afterACommitWord: boolean): boolean {
    const runs = Array.from(text.matchAll(RUN), String);
    // One run is all of them together.
    return Array.from(new Set([...runs, runs.join('_')])).some((run) =>
        isDrawn(run, afterACommitWord),
    );
}

/**
 * Whether `run` is long, and holds a piece that is long on its own and mixes letters with digits or
 * capitals with small letters, or a capital, a small letter and a digit in what is no word. A digest
 * after the name of its hash, `sha256:…`, is a name.
 */
function isDrawn(run: string, afterACommitWord: boolean): boolean {
    if (run.length < KEY_LENGTH) {
        return false;
    }
    const pieces = run.split(JOINT);
    const drawn: string[] = [];
    let worded = false;
    for (const [at, piece] of pieces.entries()) {
        const commit = afterACommitWord && piece.length === COMMIT;
        const hashed = commit || /^(?:sha\d+|md5)$/i.test(String(pieces[at - 1]));
        if (hashed && /^[0-9a-f]*$/.test(piece)) {
            continue;
        }
        if (isWords(piece)) {
            worded ||= piece.length > SHORT;
        } else {
            drawn.push(piece);
        }
    }
    if (drawn.some((piece) => piece.length >= KEY_LENGTH)) {
        return true;
    }
    const held = drawn.join('');
    return (
        /\d/.test(held) &&
        /[A-Z]/.test(held) &&
        /[a-z]/.test(held) &&
        (!worded || drawn.some((piece) => piece.length > SHORT))
    );
}

/**
 * Whether `piece` is a number, a word in one case or with a capital first, or words written
 * together, `getUserById2`: those are three letters long on the average at the least, and what is
 * drawn at random changes case sooner.
 */
function isWords(piece: string): boolean {
    const letters = piece.replace(/(?<!\d)\d+$/, '');
    if (letters === '') {
        return true;
    }
    if (/\d/.test(letters)) {
        return false;
    }
    // Of several capitals in front of small letters, the last one opens the next word.
    const words = letters.split(/(?<=[a-z])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])/).length;
    const digits = piece.length - letters.length;
    const joined =
        /[A-Z]/.test(letters) && /[a-z]/.test(letters) && letters.length >= SHORT * words;
    return (joined && digits <= MOST_NUMBER) || (digits === 0 && words === 1);
}
