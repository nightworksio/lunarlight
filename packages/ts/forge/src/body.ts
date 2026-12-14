// A body as the Rust crate writes one: JSON, each object's members in the order of their keys'
// bytes, with no space between them.

import { byBytes } from '@nightworksio/lunarlight-bytes';
import { quoted } from '@nightworksio/lunarlight-json';

/** A value of a body: a text, a number, a bool, `null`, a list of values, or an object of them. */
export type Sent = string | number | boolean | null | readonly Sent[] | Members;

/** An object of a body: its values by their names, an interface as a recursive `Record` is no type. */
export interface Members {
    readonly [name: string]: Sent;
}

/**
 * `members` written as JSON, as the Rust crate writes a body: its members in the order of their
 * keys' bytes, with no space between them, and each text as `quoted` writes it.
 */
export function bodyOf(members: Members): string {
    const sorted = Object.entries(members).sort(([one], [other]) => byBytes(one, other));
    const written = sorted.map(([name, held]) => `${quoted(name)}:${valueOf(held)}`);
    return `{${written.join(',')}}`;
}

/** `held` written as JSON. */
function valueOf(held: Sent): string {
    if (typeof held === 'string') {
        return quoted(held);
    }
    if (typeof held === 'number' || typeof held === 'boolean' || held === null) {
        return String(held);
    }
    if (isList(held)) {
        return `[${held.map(valueOf).join(',')}]`;
    }
    return bodyOf(held);
}

/** Whether `held` is a list, which `Array.isArray` does not narrow a read-only one to. */
function isList(held: readonly Sent[] | Members): held is readonly Sent[] {
    return Array.isArray(held);
}
