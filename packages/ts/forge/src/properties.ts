// The custom properties GitHub sets on a repository, wherever it describes one.

import { byBytes } from '@nightworksio/lunarlight-shared';

import { type Members, items, malformed, maybe, textIn, within } from './read.ts';

/** A repository's custom properties, each with its values, in the order of their names. */
export type Properties = readonly (readonly [string, readonly string[]])[];

/**
 * Each custom property GitHub's `custom_properties` sets, with its values, by name: one text, or
 * several for a property of several choices; one GitHub leaves unset, `null`, is left out. Nothing
 * where GitHub names none of them at all.
 */
export function propertiesOf(found: Members): Properties | undefined {
    const node = maybe(found, 'custom_properties');
    if (node === undefined) {
        return undefined;
    }
    if (node.kind !== 'object') {
        throw malformed(node);
    }
    const set: (readonly [string, readonly string[]])[] = [];
    for (const value of within(node)) {
        if (value.kind === 'null') {
            continue;
        }
        const values = value.kind === 'string' ? [textIn(value)] : items(value).map(textIn);
        // A map of the crate's keeps the last of a name written twice, having read each.
        if (!value.shadowed) {
            set.push([value.name(), values]);
        }
    }
    return set.sort(([a], [b]) => byBytes(a, b));
}
