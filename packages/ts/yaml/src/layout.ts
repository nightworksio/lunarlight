// How a text lays its collections out, and a value written the same way, as the Rust crate's
// `edit::layout` does both.

import type { Read } from './edit.ts';
import { column, opensFlow, scalarEnd } from './places.ts';
import { blanks } from './properties.ts';
import type { Quoting } from './read.ts';
import { key, scalar } from './spell.ts';
import type { Piece } from './tree.ts';

/** How far a mapping within another is indented, where the text does not say. */
const STEP = 2;

/**
 * How far past the `-` of an item what the item says starts: a mapping's keys, or the `-` of a
 * sequence's first item.
 */
export const ITEM = 2;

/** How far a text indents what its block mappings hold. */
export interface Layout {
    /** A block mapping within another, past the keys of the one around it. */
    readonly step: number;
    /**
     * The `-` of a block sequence's items, past the key it is the value of: none for a text that
     * writes them at the key's own column.
     */
    readonly dash: number;
}

/**
 * How `chars`, which reads as `reads`, lays out the first block mapping within another and the first
 * block sequence under a key. A text that has none indents a mapping by two spaces, and a sequence as
 * it does a mapping. @internal
 */
export function layoutOf(chars: readonly string[], reads: readonly Read[]): Layout {
    let step: number | undefined;
    let dash: number | undefined;
    // The column of the keys of each open collection that is a mapping in no braces: a block one, or
    // a pair alone in a sequence's brackets, in which every collection is in brackets of its own.
    const open: (number | undefined)[] = [];
    // Where the last scalar ends, which is the key of a collection under one.
    let key = 0;
    for (const { event, start, end } of reads) {
        if (event.kind === 'MappingStart' || event.kind === 'SequenceStart') {
            const around = open.at(-1);
            const flow = opensFlow(chars, start, end);
            const keys = event.kind === 'MappingStart' && !flow ? column(chars, end) : undefined;
            if (around !== undefined && !flow) {
                if (keys === undefined) {
                    dash ??= dashed(chars, key, around);
                } else {
                    step ??= keys - around;
                }
            }
            open.push(keys);
        } else if (event.kind === 'MappingEnd' || event.kind === 'SequenceEnd') {
            open.pop();
        } else if (event.kind === 'Scalar') {
            key = scalarEnd(chars, start, end, event.style);
        }
    }
    step ??= STEP;
    return { step, dash: dash ?? step };
}

/**
 * How far past the column `keys` the `-` is that follows the `:` of the key that ends at `key`, where
 * no anchor stands between them.
 */
function dashed(chars: readonly string[], key: number, keys: number): number | undefined {
    // The sequence is the key's value, so a `:` is what comes next.
    const at = blanks(chars, blanks(chars, key) + 1);
    return chars[at] === '-' ? column(chars, at) - keys : undefined;
}

/** Whether `pieces`, one whole value, is a collection that holds something. @internal */
export function holdsSome(pieces: readonly Piece[]): boolean {
    const [first] = pieces;
    return first?.kind === 'open' && !first.empty;
}

/** A collection that is open, and the column its keys or its `-` are at. */
interface Level {
    readonly mapping: boolean;
    readonly column: number;
}

/** The column of a collection within `level`, or `from` where it is within none. */
function columnWithin(
    level: Level | undefined,
    mapping: boolean,
    layout: Layout,
    from: number,
): number {
    if (level === undefined) {
        return from;
    }
    if (!level.mapping) {
        return level.column + ITEM;
    }
    return level.column + (mapping ? layout.step : layout.dash);
}

/**
 * `pieces`, a mapping or a sequence that holds something, as a block whose keys or `-` are at `from`,
 * its lines parted by `end`: what follows the margin of the first line, up to the end of the last,
 * which has no line end.
 *
 * A line is indented by as much as the text indents, so what is written can be far more than what it
 * says: it stops once it is longer than `room`. The whole is refused for its bytes once it is read
 * back, at the same byte, as what comes before that byte is written all the same. @internal
 */
export function blockOf(
    pieces: readonly Piece[],
    layout: Layout,
    from: number,
    room: number,
    end: string,
    quoting: Quoting,
): string {
    let written = '';
    const open: Level[] = [];
    // Whether the next key or `-` stands where what is written ends: the first, and the first of a
    // collection that is an item itself.
    let beside = true;
    for (const piece of pieces) {
        if (written.length > room) {
            break;
        }
        if (piece.kind === 'close') {
            open.pop();
            continue;
        }
        const level = open.at(-1);
        const item = level?.mapping === false;
        if (level !== undefined && (item || piece.kind === 'key')) {
            written += beside ? '' : end + ' '.repeat(level.column);
            written += item ? '-' : '';
            beside = false;
        }
        if (piece.kind === 'key') {
            written += `${key(piece.name, false, quoting)}:`;
        } else if (piece.kind === 'scalar') {
            written += ` ${scalar(piece.value, undefined, false, quoting)}`;
        } else {
            const { mapping, empty } = piece;
            open.push({ mapping, column: columnWithin(level, mapping, layout, from) });
            if (empty) {
                written += mapping ? ' {}' : ' []';
            } else if (item) {
                written += ' ';
                beside = true;
            }
        }
    }
    return written;
}

/** What a collection on one line opens and closes with. */
function bracketsOf(mapping: boolean): { readonly opens: string; readonly closes: string } {
    return mapping ? { opens: '{', closes: '}' } : { opens: '[', closes: ']' };
}

/**
 * `pieces`, one whole value, on one line, its collections in brackets and braces, as it is written
 * inside some or where it holds nothing. @internal
 */
export function flowOf(pieces: readonly Piece[], quoting: Quoting): string {
    let written = '';
    const open: boolean[] = [];
    // Whether the next entry is the first of what holds it.
    let first: boolean | undefined;
    for (const piece of pieces) {
        if (piece.kind === 'close') {
            written += bracketsOf(piece.mapping).closes;
            open.pop();
            first = false;
            continue;
        }
        if (piece.kind === 'key' || open.at(-1) === false) {
            written += first === true ? '' : ', ';
            first = false;
        }
        if (piece.kind === 'key') {
            written += `${key(piece.name, true, quoting)}: `;
        } else if (piece.kind === 'scalar') {
            written += scalar(piece.value, undefined, true, quoting);
        } else {
            written += bracketsOf(piece.mapping).opens;
            open.push(piece.mapping);
            first = true;
        }
    }
    return written;
}
