// A value written one way only, as RFC 8785, the JSON Canonicalization Scheme, writes it, so that
// two parties that hash or sign a value hash and sign the same bytes, as the Rust crate's
// `Document::canonical` writes it.
//
// RFC 8785 writes a value as ECMAScript's `JSON.stringify` does: members sorted by their keys'
// UTF-16 code units, no space, strings escaped only where JSON must, and every number as
// ECMAScript writes the double it reads as. A value whose canonical form would differ from what its
// author meant has none: an object that has a key twice, a number past the largest double, and,
// unless the caller asks otherwise, an integer that no double holds.

import { byUnits } from '@nightworksio/lunarlight-shared';

import type { ReadNode, Source } from './document.ts';
import { JsonError } from './error.ts';
import { number, quoted } from './write.ts';

/**
 * What becomes of a number written as an integer that the double it reads as writes otherwise,
 * such as `9007199254740993`, which reads as `9007199254740992`.
 *
 * RFC 8785 reads every number as a double, so such an integer is written as another number. An
 * identifier or an amount written as an integer is rarely meant as a double, and changing it
 * silently is a bug that a signature then makes lasting, so by default, `exact`, it is refused as
 * `inexact`, and its author can write it as a string instead. `rounded` reads it as the double
 * nearest to it and writes that double, as RFC 8785 reads every number.
 */
export type Integers = 'exact' | 'rounded';

/** What is still to be written: text as it is, or a value. */
type Pending = string | ReadNode;

/**
 * The value `root` of the document read from `source`, written as RFC 8785 writes it.
 *
 * Nothing recurses: what is left to write is held in a list, so no depth of nesting overflows the
 * stack.
 *
 * @throws {JsonError} `repeated` at the later key of an object's first key in sorted order that it
 * has twice, `overflow` for a number past the largest double, and `inexact` for an integer that
 * `integers` refuses, each at the value that has no canonical form, met in the order the value is
 * written in
 */
export function canonical(source: Source, root: ReadNode, integers: Integers): string {
    let out = '';
    const pending: Pending[] = [root];
    for (let next = pending.pop(); next !== undefined; next = pending.pop()) {
        if (typeof next === 'string') {
            out += next;
            continue;
        }
        // Pushed last first, so the first is taken next.
        for (const part of written(source, next, integers).reverse()) {
            pending.push(part);
        }
    }
    return out;
}

/** What `node` is written as: its text, and for an array or an object, its values among it. */
function written(source: Source, node: ReadNode, integers: Integers): Pending[] {
    switch (node.kind) {
        case 'array':
            return ['[', ...between(node.children.map((item) => [item])), ']'];
        case 'object':
            return [
                '{',
                ...between(
                    sorted(source, node).map((member) => [`${quoted(member.name())}:`, member]),
                ),
                '}',
            ];
        case 'number':
            return [numberOf(source, node, integers)];
        default:
            // A string says its text and a bool itself, and `null` says nothing.
            return [JSON.stringify(node.said ?? null)];
    }
}

/** Each of `groups`, a comma between each and the next. */
function between(groups: readonly Pending[][]): Pending[] {
    return groups.flatMap((group, at) => (at === 0 ? group : [',', ...group]));
}

/**
 * The members of the object `node` in the order RFC 8785 writes them: by their keys' UTF-16 code
 * units, which is `byUnits`'s order and differs from the order of their bytes
 * past U+FFFF. Members of one key keep the order they are written in, and the later of the first
 * two that are is where the object is refused.
 */
function sorted(source: Source, node: ReadNode): ReadNode[] {
    const groups = new Map<string, ReadNode[]>(
        node.children
            .map((member) => member.name())
            .toSorted(byUnits)
            .map((name) => [name, []]),
    );
    for (const member of node.children) {
        groups.get(member.name())?.push(member);
    }
    const members = [...groups.values()].flat();
    const later = members.find((member, at) => members[at - 1]?.name() === member.name());
    if (later !== undefined) {
        throw new JsonError('repeated', source.bytes, later.start());
    }
    return members;
}

/**
 * The number `node` holds, as ECMAScript writes the double it reads as; refused where it has no
 * canonical form.
 */
function numberOf(source: Source, node: ReadNode, integers: Integers): string {
    // A number of a document is written as JSON writes one, which ECMAScript reads every one of:
    // one too large to hold reads as infinite, which JSON writes no number for.
    const raw = String(node.said);
    const value = Number(raw);
    const text = number(value);
    if (text === undefined) {
        throw new JsonError('overflow', source.bytes, node.span[0]);
    }
    if (integers === 'exact' && !/[.eE]/.test(raw) && !names(value, raw)) {
        throw new JsonError('inexact', source.bytes, node.span[0]);
    }
    return text;
}

/**
 * Whether the integer `raw` is the same decimal number as the double `value` it reads as: the
 * canonical text then names what its author wrote, and a reader gets it back. The double of an
 * integer is an integer, written in full as its shortest digits and the zeros after them.
 */
function names(value: number, raw: string): boolean {
    const exponential = Math.abs(value).toExponential();
    const at = exponential.indexOf('e');
    const digits = exponential.slice(0, at).replace('.', '');
    const whole = digits + '0'.repeat(Number(exponential.slice(at + 1)) + 1 - digits.length);
    return raw === whole || raw === `-${whole}`;
}
