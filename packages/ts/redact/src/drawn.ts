// Markers drawn from the value they stand for, so that two places that held one secret can be told
// to be the same without showing it.
//
// A drawn marker is an HMAC of the value under a key, cut short. The key is the point. A plain hash
// of a PIN is found by hashing the ten thousand there are, and a password's by hashing a list of
// them: whoever read the log would hold the secret. Under a key the reader does not have, no guess
// can be tried.

import { joined, lossy, sha256, utf8 } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';

import { anyOf, noneOf } from './bytes.ts';
import { RuleError } from './error.ts';
import { ONE_WORD } from './fields.ts';
import { type Range, run } from './scan.ts';
import { word } from './values.ts';

/**
 * What a drawn marker begins with. No name shown in a marker holds a `~`, so a drawn marker is never
 * read as one that names a secret.
 */
export const DRAWN = '[REDACTED:~';

/**
 * How many bytes of the HMAC a marker writes, as twice as many digits.
 *
 * Enough that two secrets of one log share a marker by accident about once in four thousand million
 * pairs, and no more, as whoever comes to hold the key learns the less of a value the less of its
 * HMAC there is.
 */
export const DRAWN_BYTES = 4;

/** How long a drawn marker is: what it begins with, its digits and `]`. */
export const DRAWN_LENGTH: number = DRAWN.length + 2 * DRAWN_BYTES + 1;

/**
 * The fewest bytes of a key: as many as the hash under it has, which is what RFC 2104 asks of an
 * HMAC's key.
 */
export const SHORTEST_MARKER_KEY = 32;

/** A drawn marker, looked for in a text no longer than one. */
const FORM = /\[REDACTED:~[0-9a-f]{8}\]/u;

/**
 * What the key markers are drawn with is made for, so that one key an application also signs with
 * never shows a part of a signature.
 */
const PURPOSE = 'lunarlight-redact marker';

/** How many bytes SHA-256 reads at once, which is what an HMAC fills its key up to. */
const BLOCK = 64;

const isSpace = anyOf(' \t');
const isNoSpace = noneOf(' \t');

/** The key markers are drawn with. Nothing about it shows a byte of it. */
export class MarkerKey {
    readonly #made: Uint8Array;

    /**
     * The key whose bytes are the UTF-8 of `key`.
     *
     * @throws {@link RuleError} where it is shorter than {@link SHORTEST_MARKER_KEY} bytes.
     */
    constructor(key: string) {
        const given = utf8(key);
        if (given.length < SHORTEST_MARKER_KEY) {
            throw new RuleError(
                'marker_key',
                `the key markers are drawn with is shorter than ${SHORTEST_MARKER_KEY} bytes`,
            );
        }
        this.#made = hmac(given, utf8(PURPOSE));
    }

    /**
     * The marker drawn from `value`, without the scheme of a header before it: a token is one in
     * `Authorization: Bearer` and in a query alike.
     */
    marker(value: Uint8Array): string {
        return `${DRAWN}${hex(hmac(this.#made, bare(value)).subarray(0, DRAWN_BYTES))}]`;
    }
}

/**
 * The HMAC-SHA256 (RFC 2104) of `message` under `key`. The platform's is waited for, and a redactor
 * answers at once.
 */
function hmac(key: Uint8Array, message: Uint8Array): Uint8Array {
    const block = new Uint8Array(BLOCK);
    block.set(key.length > BLOCK ? sha256(key) : key);
    const under = (pad: number, read: Uint8Array): Uint8Array =>
        sha256(joined([block.map((byte) => byte ^ pad), read]));
    return under(0x5c, under(0x36, message));
}

/**
 * `value` without one of {@link ONE_WORD}'s schemes, and the spaces after it, where it begins with
 * one.
 */
function bare(value: Uint8Array): Uint8Array {
    const scheme = run(value, isNoSpace, 0);
    const token = run(value, isSpace, scheme);
    return token > scheme && ONE_WORD.includes(word(value, [0, scheme]))
        ? value.subarray(token)
        : value;
}

/**
 * Where the drawn marker that begins at `start` of `text` is, where one does: whoever's key drew it,
 * as a text redacted elsewhere is left too.
 */
export function drawnAt(text: Uint8Array, start: number): Range | undefined {
    const end = start + DRAWN_LENGTH;
    return FORM.test(lossy(text.subarray(start, end))) ? [start, end] : undefined;
}
