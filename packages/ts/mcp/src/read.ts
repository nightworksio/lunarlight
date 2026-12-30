// What a message says at a place, read from the values `json` read it into.

import { lossy, utf8 } from '@nightworksio/lunarlight-shared';
import type { Limits as JsonLimits, Node, parse } from '@nightworksio/lunarlight-json';

/**
 * The value of the member `name` of `node`, where it is an object that has one, and the last of
 * them where it is written more than once. An item of an array has no name, so an array has no
 * member.
 */
export function member(node: Node | undefined, name: string): Node | undefined {
    return node?.children.findLast((child) => child.name() === name);
}

/** What the member `name` of `node` says, where it is a string. */
export function saidOf(node: Node | undefined, name: string): string | undefined {
    const found = member(node, name);
    return found?.kind === 'string' ? String(found.said) : undefined;
}

/** The member `name` of `node`, where it is an object. */
export function objectOf(node: Node | undefined, name: string): Node | undefined {
    const found = member(node, name);
    return found?.kind === 'object' ? found : undefined;
}

/** The value `node` of `message` as it is written there, every byte of it. */
export function writtenAt(message: string, node: Node): string {
    return lossy(utf8(message).subarray(node.span[0], node.span[1]));
}

/**
 * Whether `text` is one JSON object as `read` reads it within `limits`: `parse`, or `parseUnique`
 * where no member may be named twice.
 */
export function isObject(text: string, limits: JsonLimits, read: typeof parse): boolean {
    try {
        return read(text, limits).root().kind === 'object';
    } catch {
        return false;
    }
}
