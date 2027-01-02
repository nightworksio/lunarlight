// A mapping or a sequence written over a scalar, as a block, as the Rust crate's `edit::plant`
// writes one.
//
// A block is lines of its own, and a scalar stands beside its key or its `-`, so the two do not take
// the same place. A scalar on a line of its own gives the block its column. So does an item, whose
// block starts right after its `-`, unless a comment stands beside it. Anywhere else the block
// starts on the next line, and what stood beside the scalar, a comment, is left where it is, beside
// the key or the `-`.

import { trimmedEnd } from '@nightworksio/lunarlight-shared';

import { headerEnd, lineStop } from './block.ts';
import type { Target } from './edit.ts';
import { blockOf, ITEM, type Layout } from './layout.ts';
import { column, dash, lineEnd } from './places.ts';
import { own } from './properties.ts';
import type { Options } from './read.ts';
import type { Piece } from './tree.ts';

/**
 * The text with the characters `from` up to `to` of the scalar `target`, or the place where one
 * written as nothing would be, as `pieces`, a mapping or a sequence that holds something. @internal
 */
export function planted(
    chars: readonly string[],
    target: Target,
    [from, to]: readonly [number, number],
    pieces: readonly Piece[],
    layout: Layout,
    options: Options,
): string {
    const before = chars.slice(0, from).join('');
    // What stands beside the scalar on its line, which stays, and where the text goes on: a block's
    // comment is after its mark, before its lines.
    const marked = target.style === 'literal' || target.style === 'folded';
    const past = marked ? headerEnd(chars, own(chars, target.start)) : to;
    const stop = lineStop(chars, past);
    const beside = trimmedEnd(chars.slice(past, stop).join(''), ' \t');
    const after = chars.slice(Math.max(stop, to)).join('');
    const end = lineEnd(chars);
    const room = options.limits().mostBytes();
    const lines = (at: number) => blockOf(pieces, layout, at, room, end, options.quoting());
    const deep = column(chars, from);
    const alone = chars.slice(from - deep, from).every((character) => character === ' ');
    const item = target.around === 'sequence';
    if (alone || (item && beside === '')) {
        const gap = alone || before.endsWith(' ') ? '' : ' ';
        return `${before}${gap}${lines(deep + gap.length)}${beside}${after}`;
    }
    const [first] = pieces;
    const step = first?.kind === 'open' && first.mapping ? layout.step : layout.dash;
    // The document's own value has nothing around it, and stands beside its `---` alone.
    const held = target.holder === undefined ? 0 : target.holder + step;
    const at = item ? Number(dash(chars, from)) + ITEM : held;
    const margin = ' '.repeat(at);
    return `${trimmedEnd(before, ' \t')}${beside}${end}${margin}${lines(at)}${after}`;
}
