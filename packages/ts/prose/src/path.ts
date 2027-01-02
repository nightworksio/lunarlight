// A path of a file system.

import { ALNUM, LETTERS, among, isLetterOrDigit, madeOf } from './written.ts';

/**
 * The marks a segment of a path takes beside letters and digits.
 *
 * The list is short on purpose. White space is left out, so that a sentence with a slash in it is
 * no path, and so is every character a regular expression is written with but the dot, so that
 * `/a+b/i` is read as one.
 */
export const PATH_MARKS = '-_.~@%,=';

/**
 * The most characters of an extension. A relative path is told from `and/or` by its last segment
 * having one.
 */
export const MOST_EXTENSION = 12;

/**
 * Whether `text` is a path: `/a/b`, `./x`, `../x`, `~/x`, `C:\x`, `\\server\share`, or a relative
 * one whose last segment has an extension, `a/b.ext`.
 *
 * A path that starts with a drive, two backslashes or a dot and a backslash is Windows's, and its
 * segments are parted by either slash. Every other is parted by `/` alone.
 */
export function isPath(text: string): boolean {
    if (among(LETTERS, text[0]) && text[1] === ':' && among(String.raw`\/`, text[2])) {
        return hasSegments(text.slice(3), true);
    }
    if (text.startsWith('\\\\')) {
        return text.length > 2 && hasSegments(text.slice(2), true);
    }
    if (text.startsWith('/')) {
        return text.length > 1 && hasSegments(text.slice(1), false);
    }
    // `~`, `.` and `..` are segments like any other, so the whole text is read, and what follows
    // them says which slashes part it.
    for (const start of ['~', '.', '..']) {
        if (text.startsWith(`${start}/`)) {
            return hasSegments(text, false);
        }
        if (text.startsWith(`${start}\\`)) {
            return hasSegments(text, true);
        }
    }
    return isRelative(text);
}

/** Whether every character of `segment` is one a segment is written with. */
function isNamed(segment: string): boolean {
    return Array.from(segment).every(
        (character) => PATH_MARKS.includes(character) || isLetterOrDigit(character),
    );
}

/**
 * Whether `rest` is segments with one slash between each two, a backslash counting as one where
 * `windows` says so. The last may be empty, as the path of a directory ends in a slash, and no
 * other.
 */
function hasSegments(rest: string, windows: boolean): boolean {
    const segments = (windows ? rest.replaceAll('\\', '/') : rest).split('/');
    return segments.every(
        (segment, at) => isNamed(segment) && (segment !== '' || at === segments.length - 1),
    );
}

/**
 * Whether `text` is a relative path whose last segment has an extension: a letter, then letters
 * and digits, {@link MOST_EXTENSION} at most.
 *
 * The extension is what follows the last dot of the text. It holds no slash, so that dot is in the
 * last segment; and a text without a dot is all extension, which the slash a path holds keeps it
 * from being.
 */
function isRelative(text: string): boolean {
    const extension = text.slice(text.lastIndexOf('.') + 1);
    return (
        text.includes('/') &&
        among(LETTERS, extension[0]) &&
        extension.length <= MOST_EXTENSION &&
        madeOf(ALNUM, extension) &&
        hasSegments(text, false)
    );
}
