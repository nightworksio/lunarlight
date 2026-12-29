// A value read for checking: what it says, and where it stands.
//
// A check asks the same value many times, from many schemas, so it is read once out of `json`'s
// tree into one of its own, with its numbers as decimals, its strings with how many characters they
// have, and each member that a later one of the same key hides left out, as every reader that keeps
// one of two keeps the later.

import type { Node } from '@nightworksio/lunarlight-json';

import { Decimal } from './number.ts';

/** What a value says, by the name `type` gives its kind; an integer is a `number` here. */
export type Said =
    | { readonly kind: 'null' }
    | { readonly kind: 'boolean'; readonly value: boolean }
    | { readonly kind: 'number'; readonly number: Decimal; readonly written: string }
    | {
          readonly kind: 'string';
          readonly text: string;
          /**
           * How many characters it has, counted once as it is read: a check asks a string's length
           * of many schemas and spends work by it, and counting it again at each would be work that
           * no limit sees.
           */
          readonly characters: number;
      }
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

/** A member of an object: its key, how many characters it has, where it stands, and its value. */
export interface Member {
    readonly key: string;
    readonly keyCharacters: number;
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
            // `json` reads no number without a digit.
            const written = String(said);
            return { kind: 'number', number: Decimal.written(written), written };
        }
        case 'string': {
            const text = String(said);
            return { kind: 'string', text, characters: characters(text) };
        }
        case 'array':
            return { kind: 'array', items: node.children.map(heldOf) };
        case 'object': {
            // Every member of an object has its key; one a later member hides is passed over.
            const members = node.children.flatMap((member): Member[] => {
                const { key } = member;
                return key === undefined || member.shadowed
                    ? []
                    : [
                          {
                              key: key.name,
                              keyCharacters: characters(key.name),
                              keySpan: key.span,
                              value: heldOf(member),
                          },
                      ];
            });
            const byKey = new Map(members.map((member) => [member.key, member.value] as const));
            return { kind: 'object', members, byKey };
        }
    }
}

/**
 * How many characters `text` has, each a code point, as JSON Schema counts a length: its code
 * units, less the second of each surrogate pair. `json` reads no half of one alone.
 */
export function characters(text: string): number {
    let count = text.length;
    for (let at = 0; at < text.length; at += 1) {
        const unit = text.charCodeAt(at);
        // The second half of a pair is the same character as the first.
        if (unit >= 0xdc00 && unit <= 0xdfff) {
            count -= 1;
        }
    }
    return count;
}

/**
 * The work of looking `characters` characters up or comparing them: as many, and one for a string
 * that has none, as a lookup is work whatever it finds.
 */
export function textCost(characters: number): number {
    return Math.max(characters, 1);
}

/**
 * What comparing `one` with `other` costs: the characters of the shorter of two strings, the
 * significant digits of the shorter of two numbers, and one for any other pair, never less than one.
 */
function pairCost(one: Said, other: Said): number {
    if (one.kind === 'string' && other.kind === 'string') {
        return textCost(Math.min(one.characters, other.characters));
    }
    if (one.kind === 'number' && other.kind === 'number') {
        return Math.min(one.number.cost(), other.number.cost());
    }
    return 1;
}

/**
 * Whether `one` and `other` are equal as JSON Schema compares values: numbers as numbers, so `1`
 * is `1.0`, objects whatever the order of their members, and arrays item by item.
 *
 * `spend` is asked for each pair of values compared before it is, with what comparing it costs, and
 * stops the comparison where it throws. A member is found among the other's by its key at once,
 * and `spend` is asked for each key looked up with its characters, at least one.
 */
export function equal(one: Held, other: Held, spend: (cost: number) => void): boolean {
    spend(pairCost(one.said, other.said));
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
                    spend(textCost(member.keyCharacters));
                    const theirs = right.byKey.get(member.key);
                    return theirs !== undefined && equal(member.value, theirs, spend);
                })
            );
    }
}
