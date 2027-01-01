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
 * How each of `known` is shown, and the markers beside `marker` that show them, each once: a value
 * with a text of its own by that, one of a name that is shown by the marker that names it, where they
 * are shown `byName`, and every other by the marker.
 *
 * Nothing is said of any where none is shown otherwise than by the marker.
 */
export function shownBy(
    marker: string,
    byName: boolean,
    known: readonly {
        readonly name?: string | undefined;
        readonly replacement?: string | undefined;
    }[],
): { walls: Uint8Array[]; shown: Shown[] } {
    if (!byName && known.every(({ replacement }) => replacement === undefined)) {
        return { walls: [], shown: [] };
    }
    const walls = new Map<string, Uint8Array>();
    const shown = known.map(({ name, replacement }): Shown => {
        const named = byName && name !== undefined && isShown(name) ? redaction(name) : undefined;
        const wall = replacement ?? named;
        if (wall === undefined || wall === marker) {
            return 'plain';
        }
        const held = walls.get(wall) ?? utf8(wall);
        walls.set(wall, held);
        return held;
    });
    return { walls: [...walls.values()], shown };
}
