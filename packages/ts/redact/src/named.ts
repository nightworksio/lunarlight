// The names a known value is shown by in its marker.

import { utf8 } from '@nightworksio/lunarlight-shared';
import { redaction } from '@nightworksio/lunarlight-secret';

import type { Shown } from './taken.ts';

/**
 * The longest name, in bytes, a known value is shown by in its marker. A name is a configuration's
 * word for a secret, and a longer one is more likely a value than a name, and makes a log line hard
 * to read.
 */
export const LONGEST_SHOWN_NAME = 64;

/**
 * The signs a name shown in a marker may hold beside the ASCII letters and digits: none that ends a
 * marker, begins another, or breaks a line.
 */
export const SHOWN_NAME_SIGNS = '-._';

/** The ASCII letters and digits, each of which a shown name may hold. */
const ALPHANUMERIC = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789';

/**
 * Whether a known value of `name` is shown by it in its marker: a name of one to
 * {@link LONGEST_SHOWN_NAME} ASCII letters, digits and {@link SHOWN_NAME_SIGNS}. Any other is written
 * as no name, since a name that could hold anything could hold a secret, or a marker's end.
 */
function isShown(name: string): boolean {
    return (
        name.length >= 1 &&
        name.length <= LONGEST_SHOWN_NAME &&
        Array.from(name).every(
            (sign) => ALPHANUMERIC.includes(sign) || SHOWN_NAME_SIGNS.includes(sign),
        )
    );
}

/**
 * How each of `known` is shown, where the known values are named, and the named markers that show
 * them, each once: a value of a name that is shown by the marker that names it, and one of none, or
 * of a name that is not, as the marker.
 */
export function shownBy(known: readonly { readonly name?: string | undefined }[]): {
    walls: Uint8Array[];
    shown: Shown[];
} {
    const walls = new Map<string, Uint8Array>();
    const shown = known.map(({ name }): Shown => {
        if (name === undefined || !isShown(name)) {
            return 'plain';
        }
        const wall = redaction(name);
        const held = walls.get(wall) ?? utf8(wall);
        walls.set(wall, held);
        return held;
    });
    return { walls: [...walls.values()], shown };
}
