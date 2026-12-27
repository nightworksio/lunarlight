// What tells a key from a name where it stands in a path, by its letters alone. A key is drawn at
// random, and a name is written by somebody: a title, a slug, a date and a version are made of words
// and numbers, parted by what parts words. So a text is read piece by piece, and what is a word or a
// number says nothing of a key.

import { segmentWords } from './names.ts';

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

/** What follows the opening of a vendor's key. */
interface Body {
    /** The characters beside letters and digits it may hold. */
    readonly joints: string;
    /** How many characters it has at the least. */
    readonly least: number;
}

/**
 * What the keys of a vendor open with, and what follows: that makes a key of it, though it reads as
 * words. Fewer characters are the rest of a name, as in `hf_transfer`. The crate says where each is
 * from.
 */
export const KEY_PREFIXES: Readonly<Record<string, Body>> = {
    AIza: { joints: '_-', least: 30 },
    AKIA: { joints: '', least: 16 },
    ASIA: { joints: '', least: 16 },
    'GOCSPX-': { joints: '_-', least: 10 },
    'SG.': { joints: '._-', least: 61 },
    cfat_: { joints: '_-', least: 40 },
    cfk_: { joints: '_-', least: 40 },
    cfoat_: { joints: '._-', least: 20 },
    cfut_: { joints: '_-', least: 40 },
    doo_v1_: { joints: '', least: 64 },
    dop_v1_: { joints: '', least: 64 },
    dor_v1_: { joints: '', least: 64 },
    gho_: { joints: '', least: 20 },
    ghp_: { joints: '', least: 20 },
    ghr_: { joints: '', least: 20 },
    ghs_: { joints: '', least: 20 },
    ghu_: { joints: '', least: 20 },
    github_pat_: { joints: '_', least: 20 },
    'glpat-': { joints: '._-', least: 20 },
    hf_: { joints: '', least: 34 },
    lin_api_: { joints: '', least: 40 },
    lin_oauth_: { joints: '', least: 40 },
    npm_: { joints: '', least: 36 },
    'pypi-AgEI': { joints: '_-', least: 61 },
    rk_live_: { joints: '', least: 10 },
    rk_test_: { joints: '', least: 10 },
    shpat_: { joints: '', least: 32 },
    shpca_: { joints: '', least: 32 },
    shppa_: { joints: '', least: 32 },
    shprt_: { joints: '', least: 32 },
    shpss_: { joints: '', least: 32 },
    'sk-': { joints: '', least: 32 },
    'sk-admin-': { joints: '_-', least: 20 },
    'sk-ant-': { joints: '_-', least: 20 },
    'sk-proj-': { joints: '_-', least: 20 },
    'sk-svcacct-': { joints: '_-', least: 20 },
    sk_live_: { joints: '', least: 10 },
    sk_test_: { joints: '', least: 10 },
    whsec_: { joints: '+=', least: 10 },
    'xapp-': { joints: '-', least: 10 },
    'xoxa-': { joints: '-', least: 10 },
    'xoxb-': { joints: '-', least: 10 },
    'xoxe-': { joints: '-', least: 10 },
    'xoxo-': { joints: '-', least: 10 },
    'xoxp-': { joints: '-', least: 10 },
    'xoxr-': { joints: '-', least: 10 },
    'xoxs-': { joints: '-', least: 10 },
    'ya29.': { joints: '._-', least: 10 },
};

/**
 * Those of {@link KEY_PREFIXES} after which a key says its kind and version, `api03-`, before what is
 * counted. Without them, `sk-ant-` opens a slug.
 */
export const KEY_KINDED: readonly string[] = ['sk-ant-'];

/** A word that opens so. Of a pattern's own characters, the prefixes hold a `.` alone. */
const PREFIXED = new RegExp(
    `(?<![A-Za-z0-9])(?:${Object.entries(KEY_PREFIXES)
        .map(
            ([prefix, { joints, least }]) =>
                `${prefix.replace('.', '[.]')}${KEY_KINDED.includes(prefix) ? '[a-z]{2,8}[0-9]{2}-' : ''}[A-Za-z0-9${joints}]{${String(least)}}`,
        )
        .join('|')})`,
);

/** What stands between the runs of a text, one character or more. */
const FOREIGN = new RegExp(`[^A-Za-z0-9${JOINTS}]`);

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
    // An escape of a byte past ASCII is a part of a letter, as in `Universit%C3%A9`, and its digits
    // are none of the text's.
    const parted = text.replace(/%[89A-F][0-9A-F]/gi, ' ');
    const runs = parted.split(FOREIGN).filter((run) => run !== '');
    return (
        PREFIXED.test(parted) ||
        [...runs, runs.join('_')].some((run) => isDrawn(run, afterACommitWord))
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
    const named = pieces.filter((piece, at) => {
        const commit = afterACommitWord && piece.length === COMMIT;
        const hashed = commit || /^(?:sha\d+|md5)$/i.test(String(pieces[at - 1]));
        return !hashed || !/^[0-9a-f]*$/.test(piece);
    });
    const worded = named.some((piece) => isWords(piece) && piece.length > SHORT);
    const drawn = named.filter((piece) => !isWords(piece));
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
    const words = segmentWords(letters).length;
    const digits = piece.length - letters.length;
    const joined =
        /[A-Z]/.test(letters) && /[a-z]/.test(letters) && letters.length >= SHORT * words;
    return (joined && digits <= MOST_NUMBER) || (digits === 0 && words === 1);
}
