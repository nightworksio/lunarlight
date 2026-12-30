// The permissions a GitHub App is granted or asks for, as the Rust crate reads them: kept apart
// from the app's tokens, as an app's family reads them too.

import { byBytes } from '@nightworksio/lunarlight-shared';
import type { Node } from '@nightworksio/lunarlight-json';

import { type Members, malformed, textIn, within } from './read.ts';

/**
 * Each permission the member `permissions` of `found` names, by name, each level a text; none where
 * it is not written. Written as `null`, it is no object, as the crate reads it: an installation's,
 * and an app's that its family reads.
 *
 * @internal
 */
export function permissions(found: Members): (readonly [string, string])[] {
    const node = permissionsIn(found);
    return node === undefined ? [] : permissionsOf(node);
}

/**
 * The member `permissions` of `found`, where it is written, an object: the shape the crate reads
 * before it reads anything of what an object holds.
 *
 * @internal
 */
export function permissionsIn(found: Members): Node | undefined {
    const node = found.get('permissions');
    if (node !== undefined && node.kind !== 'object') {
        throw malformed(node);
    }
    return node;
}

/**
 * Each permission `node`, an object, names at its level, sorted by name.
 *
 * @internal
 */
export function permissionsOf(node: Node): (readonly [string, string])[] {
    // A name written twice holds its later level, as serde_json's map keeps it.
    const read = new Map<string, string>();
    for (const member of within(node)) {
        read.set(member.name(), textIn(member));
    }
    // By their UTF-8, as a Rust map orders its keys.
    return [...read].sort(([one], [other]) => byBytes(one, other));
}
