// A value an edit writes, and the pieces it is written and checked by, as the Rust crate's
// `edit::tree` takes one apart.
//
// What an edit writes is taken apart into pieces, one for each event the text it writes reads as.
// The writer writes them in order, and the check holds the events that are read back to them one
// for one, so what is written and what is asked of it cannot come apart.

import { wellFormed } from '@nightworksio/lunarlight-shared';

import type { Options } from './read.ts';
import { isTag, key, type Scalar, Tagged } from './spell.ts';

/**
 * A value an edit writes: a {@link Scalar}, a sequence as an array of values, or a mapping as a
 * `Map` or a plain object of its keys to their values.
 *
 * A plain object names the keys that are whole numbers first, whatever order they are given in: a
 * `Map` keeps every key where it stands. Where what it is written in is a block, a sequence and a
 * mapping are blocks, a line for each item and each key, and inside brackets or braces they are
 * written in some of their own. One that holds nothing is `[]` or `{}` either way.
 */
export type Tree =
    Scalar | readonly Tree[] | ReadonlyMap<string, Tree> | { readonly [name: string]: Tree };

/** What one event of a value that is written says. @internal */
export type Piece =
    /** A mapping or a sequence opens, which holds nothing where it is `empty`. */
    | { readonly kind: 'open'; readonly mapping: boolean; readonly empty: boolean }
    /** The innermost of them closes. */
    | { readonly kind: 'close'; readonly mapping: boolean }
    /** A mapping's key. */
    | { readonly kind: 'key'; readonly name: string }
    | { readonly kind: 'scalar'; readonly value: Scalar };

/**
 * @internal The most characters a key an edit writes is written in, its quotes among them. A reader
 * takes a key on one line for one only where it is no longer, as YAML lets it, and reads a longer
 * one as no YAML.
 */
export const MOST_KEY_CHARS = 1024;

/** The members of `tree`, each a key and its value, or nothing where it is no mapping. */
function pairsOf(tree: Tree): (readonly [string, Tree])[] | undefined {
    if (tree instanceof Map) {
        return Array.from(tree as ReadonlyMap<string, Tree>);
    }
    const scalar = typeof tree !== 'object' || tree === null || tree instanceof Tagged;
    return scalar || Array.isArray(tree)
        ? undefined
        : Object.entries(tree as Readonly<Record<string, Tree>>);
}

/** `value`, half a character of a text as U+FFFD, the character its UTF-8 holds in its place. */
function soundly(value: Scalar): Scalar {
    if (value instanceof Tagged) {
        return new Tagged(wellFormed(value.tag), wellFormed(value.text));
    }
    return typeof value === 'string' ? wellFormed(value) : value;
}

/**
 * @internal The pieces of `value` under the keys of `path`, each key the only one of a mapping
 * within the one before. Nothing recurses, so a value as deep as its caller could build is taken
 * apart, and every text in it is as its UTF-8 holds it.
 */
export function pieces(path: readonly string[], value: Tree): Piece[] {
    const open = { kind: 'open', mapping: true, empty: false } as const;
    const close = { kind: 'close', mapping: true } as const;
    const found: Piece[] = path.flatMap((name): Piece[] => [open, { kind: 'key', name }]);
    // What is still to be taken apart, the next last.
    const left: (Piece | { readonly kind: 'tree'; readonly tree: Tree })[] = [
        { kind: 'tree', tree: value },
    ];
    for (let next = left.pop(); next !== undefined; next = left.pop()) {
        if (next.kind !== 'tree') {
            found.push(next);
            continue;
        }
        const { tree } = next;
        const members = pairsOf(tree);
        if (members !== undefined) {
            found.push({ kind: 'open', mapping: true, empty: members.length === 0 });
            left.push(close);
            for (const [name, member] of members.reverse()) {
                left.push({ kind: 'tree', tree: member }, { kind: 'key', name: wellFormed(name) });
            }
        } else if (Array.isArray(tree)) {
            const items = tree as readonly Tree[];
            found.push({ kind: 'open', mapping: false, empty: items.length === 0 });
            left.push({ kind: 'close', mapping: false });
            for (const item of items.toReversed()) {
                left.push({ kind: 'tree', tree: item });
            }
        } else {
            found.push({ kind: 'scalar', value: soundly(tree as Scalar) });
        }
    }
    return [...found, ...path.map(() => close)];
}

/**
 * @internal Why `written` cannot be written, where one of its pieces is written as what no reader
 * takes, which would be refused as a fault of the caller's text once it is read back: `long_key` for
 * a key that is written, in a collection in brackets where `flow` says so, in more than
 * `MOST_KEY_CHARS` characters, and `tag` for a tag that is none, or any where `options` take no tags.
 */
export function unsound(
    written: readonly Piece[],
    flow: boolean,
    options: Options,
): 'long_key' | 'tag' | undefined {
    for (const piece of written) {
        if (
            piece.kind === 'key' &&
            Array.from(key(piece.name, flow, options.quoting())).length > MOST_KEY_CHARS
        ) {
            return 'long_key';
        }
        if (
            piece.kind === 'scalar' &&
            piece.value instanceof Tagged &&
            !(options.tags() && isTag(piece.value.tag))
        ) {
            return 'tag';
        }
    }
    return undefined;
}
