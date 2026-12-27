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

const WRITTEN = new RegExp(`^[A-Za-z0-9${JOINTS}]+$`);

const JOINT = new RegExp(`[${JOINTS}]`);

/**
 * Whether `text` reads as a key rather than as a name: long, of ASCII letters and digits with `-`,
 * `_`, `:`, `.`, `=` and `+` between them, and holding a run that is long on its own and mixes
 * letters with digits or capitals with small letters, or a capital, a small letter and a digit in
 * what is no word. A commit's hash is a name, and so is a digest after the name of its hash,
 * `sha256:…`.
 */
export function readsAsKey(text: string): boolean {
    if (text.length < KEY_LENGTH || !WRITTEN.test(text)) {
        return false;
    }
    const pieces = text.split(JOINT);
    const named = pieces.filter((piece, at) => !isHash(piece, pieces[at - 1]));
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

/** Whether `piece` is a commit's hash, or a digest after `before`, the name of its hash. */
function isHash(piece: string, before = ''): boolean {
    return (
        /^[0-9a-f]*$/.test(piece) && (piece.length === COMMIT || /^(?:sha\d+|md5)$/i.test(before))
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
