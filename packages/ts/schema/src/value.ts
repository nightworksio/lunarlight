// A value read for checking: what it says, and where it stands.
//
// A check asks the same value many times, from many schemas, so it is read once out of `json`'s
// tree into one of its own, with its numbers as decimals and each member that a later one of the
// same key hides left out, as every reader that keeps one of two keeps the later.

import type { Node } from '@nightworksio/lunarlight-json';

import { Decimal } from './number.ts';

/** What a value says, by the name `type` gives its kind; an integer is a `number` here. */
export type Said =
    | { readonly kind: 'null' }
    | { readonly kind: 'boolean'; readonly value: boolean }
    | { readonly kind: 'number'; readonly number: Decimal; readonly written: string }
    | { readonly kind: 'string'; readonly text: string }
    | { readonly kind: 'array'; readonly items: readonly Held[] }
    | {
          readonly kind: 'object';
          readonly members: readonly Member[];
          /**
           * Each member's value by its key, which a key is looked up in at once: a value of many
           * members held to a schema of many names is checked in time that does not grow with how
           * many members it has.
           */
          readonly byKey: ReadonlyMap<string, Held>;
      };

/** A value, and the bytes of its UTF-8 it stands at. */
export interface Held {
    readonly span: readonly [number, number];
    readonly said: Said;
}

/** A member of an object: its key, where the key stands, and its value. */
export interface Member {
    readonly key: string;
    readonly keySpan: readonly [number, number];
    readonly value: Held;
}

/**
 * The value `node` is, with everything in it. It calls itself once for each level, and `json` has
 * read no deeper than the limits.
 */
export function heldOf(node: Node): Held {
    return { span: node.span, said: saidOf(node) };
}

function saidOf(node: Node): Said {
    const { said } = node;
    switch (node.kind) {
        case 'null':
            return { kind: 'null' };
        case 'bool':
            return { kind: 'boolean', value: said === true };
        case 'number': {
            // `json` reads no number without a digit, so this is never zero for want of one.
            const written = String(said);
            return { kind: 'number', number: Decimal.read(written) ?? Decimal.zero(), written };
        }
        case 'string':
            return { kind: 'string', text: String(said) };
        case 'array':
            return { kind: 'array', items: node.children.map(heldOf) };
        case 'object': {
            const members = node.children
                .filter((member) => !member.shadowed)
                .map((member): Member => ({
                    key: member.name(),
                    keySpan: member.key?.span ?? [0, 0],
                    value: heldOf(member),
                }));
            const byKey = new Map(members.map((member) => [member.key, member.value] as const));
            return { kind: 'object', members, byKey };
        }
    }
}

/** The value of the member of an object with `key`. */
export function memberOf(value: Held, key: string): Held | undefined {
    return value.said.kind === 'object' ? value.said.byKey.get(key) : undefined;
}

/**
 * Whether `one` and `other` are equal as JSON Schema compares values: numbers as numbers, so `1`
 * is `1.0`, objects whatever the order of their members, and arrays item by item. `spend` is asked
 * once for each pair of values compared, and stops the comparison where it throws; a member is
 * found among the other's by its key at once.
 */
export function equal(one: Held, other: Held, spend: () => void): boolean {
    spend();
    const [left, right] = [one.said, other.said];
    switch (left.kind) {
        case 'null':
            return right.kind === 'null';
        case 'boolean':
            return right.kind === 'boolean' && left.value === right.value;
        case 'number':
            return right.kind === 'number' && left.number.compare(right.number) === 0;
        case 'string':
            return right.kind === 'string' && left.text === right.text;
        case 'array':
            return (
                right.kind === 'array' &&
                left.items.length === right.items.length &&
                left.items.every((item, at) => {
                    const theirs = right.items[at];
                    return theirs !== undefined && equal(item, theirs, spend);
                })
            );
        case 'object':
            return (
                right.kind === 'object' &&
                left.members.length === right.members.length &&
                left.members.every((member) => {
                    const theirs = right.byKey.get(member.key);
                    return theirs !== undefined && equal(member.value, theirs, spend);
                })
            );
    }
}
