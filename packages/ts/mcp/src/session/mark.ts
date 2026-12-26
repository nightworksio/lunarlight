// What a client names a request by, and what it asks its progress to be reported by.

import { JsonNumber, type Node, type RpcId, quoted } from '@nightworksio/lunarlight-json';

/**
 * An id a client gave, kept until its request is answered: a string, or a number as it is written.
 */
export type Mark = string | JsonNumber;

/** `node` as a mark, where it is a string or a number. */
export function markOf(node: Node | undefined): Mark | undefined {
    if (node?.kind === 'string') {
        return String(node.said);
    }
    return node?.kind === 'number' ? new JsonNumber(String(node.said)) : undefined;
}

/**
 * Whether `id` is one the protocol takes: a string, or an integer as it is written. JSON writes a
 * `-` before a number or in its exponent alone, and an exponent has an `e`, so a number of digits
 * and `-` alone is an integer.
 */
export function usable(id: RpcId | undefined): id is Mark {
    if (typeof id === 'string') {
        return true;
    }
    return id instanceof JsonNumber && !/[^\d-]/.test(id.written);
}

/**
 * `mark` as JSON writes it, which two marks are told apart by: a string in its quotes, and a number
 * as it is written, so the string `"1"` and the number `1` are two marks, as `1` and `1.0` are.
 */
export function keyOf(mark: Mark): string {
    return typeof mark === 'string' ? quoted(mark) : mark.written;
}
