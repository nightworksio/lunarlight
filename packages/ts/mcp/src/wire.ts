// JSON as a message carries it, on one line, and a count as an id or a cursor writes one.

import { isWhole } from '@nightworksio/lunarlight-shared';

/**
 * `text`, which is JSON, without the space JSON allows between its values: every character of a
 * string kept, every space, tab and line end outside one left out.
 *
 * A message on stdio is one line, and JSON written by hand has line ends between its members, while
 * a string of JSON never holds one unescaped. The numbers and the order of the members stay as
 * their author wrote them, so what is listed is what is checked.
 */
export function squeezed(text: string): string {
    let out = '';
    let quoted = false;
    let escaped = false;
    for (const character of text) {
        if (quoted) {
            out += character;
            if (escaped) {
                escaped = false;
            } else if (character === '\\') {
                escaped = true;
            } else if (character === '"') {
                quoted = false;
            }
        } else if (!' \t\n\r'.includes(character)) {
            quoted = character === '"';
            out += character;
        }
    }
    return out;
}

/**
 * The most a number may be to be the same number wherever it is read: the largest integer a JSON
 * number holds exactly in every host.
 */
export const MOST_COUNTED: number = Number.MAX_SAFE_INTEGER;

/**
 * The number `text` writes, where it is a whole number of at most `most` written in decimal the one
 * way: digits alone, with no sign and no leading zero. `most` is at most 2^53, which a number holds
 * exactly, and the two are compared as they are written, so a text of any length is read as no
 * other number than the one it writes.
 */
export function counted(text: string, most: number): number | undefined {
    if (!isWhole(text)) {
        return undefined;
    }
    const bound = String(most);
    const within = text.length < bound.length || (text.length === bound.length && text <= bound);
    return within ? Number(text) : undefined;
}

/** Each of `left` with the one of `right` at its place, for as many as both hold. */
export function zipped<Left, Right>(
    left: readonly Left[],
    right: readonly Right[],
): (readonly [Left, Right])[] {
    return left.flatMap((one, at) => {
        const other = right[at];
        return other === undefined ? [] : [[one, other] as const];
    });
}
