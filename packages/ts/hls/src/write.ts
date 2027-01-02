// A playlist written again with some of its addresses replaced, and every other byte as it was.
//
// A proxy in front of a stream rewrites the addresses of the playlists it serves, so that a player
// fetches the segments, keys and renditions through it as well. What it must not do is change
// anything else: a tag, a comment, a line end, a byte order the player relies on. So a rewrite
// changes the bytes of each address it is asked to, as `Address.span` places them, and copies the
// rest.
//
// An address is replaced only with one that reads back as itself in its place. One that would end
// its line, close its quotes, turn its line into a comment, lose its spaces to the reader, be read
// for a variable, or hold half of a character that no UTF-8 can is refused, since the playlist it
// makes says something the caller did not write.

import { holdsControl, joined, lossy, utf8, wellFormed } from '@nightworksio/lunarlight-shared';

import { PlaylistError } from './error.ts';
import type { Address } from './playlist.ts';
import { referred } from './variables.ts';

/**
 * Whether `replacement` reads back as itself, written in the place of an attribute's value, in quotes,
 * or of a line or the whole value of a tag, in none.
 */
function readable(replacement: string, quoted: boolean): boolean {
    const plain =
        replacement !== '' &&
        !holdsControl(replacement) &&
        !referred(replacement) &&
        wellFormed(replacement) === replacement;
    return plain && (quoted ? !replacement.includes('"') : !/^[# ]| $/u.test(replacement));
}

/** What writes a text again, with each address `replace` gives a new one for written as that. */
export type Rewriting = (replace: (address: Address) => string | undefined) => string;

/** What writes the text of `bytes` again with its `addresses` replaced, within `most` bytes. */
export function rewriting(
    bytes: Uint8Array,
    addresses: readonly Address[],
    most: number,
): Rewriting {
    return (replace) => rewritten(bytes, addresses, most, replace);
}

/**
 * The text of `bytes` with each of its `addresses` that `replace` gives a new one for written as
 * that, within `most` bytes.
 */
function rewritten(
    bytes: Uint8Array,
    addresses: readonly Address[],
    most: number,
    replace: (address: Address) => string | undefined,
): string {
    const parts: Uint8Array[] = [];
    let length = 0;
    let copied = 0;
    for (const address of addresses) {
        const replacement = replace(address);
        if (replacement === undefined) {
            continue;
        }
        const [start, end] = address.span;
        if (!readable(replacement, address.attribute !== undefined)) {
            throw new PlaylistError('bad_replacement', bytes, start);
        }
        const written = utf8(address.unquoted ? `"${replacement}"` : replacement);
        const kept = bytes.subarray(copied, start);
        length += kept.length + written.length;
        if (length > most) {
            throw new PlaylistError('too_large', bytes, start, most);
        }
        parts.push(kept, written);
        copied = end;
    }
    const rest = bytes.subarray(copied);
    if (length + rest.length > most) {
        throw new PlaylistError('too_large', bytes, copied, most);
    }
    parts.push(rest);
    return lossy(joined(parts));
}
