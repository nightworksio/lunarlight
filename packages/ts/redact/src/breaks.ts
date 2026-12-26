// The lines of a text, which each `\n` and each `\r` ends one of.

import { type Like, anyOf, noneOf } from './bytes.ts';
import { type Range, back, run } from './scan.ts';

/** The bytes a line ends with. No shape matches across one, which is what lets a stream let go. */
export const isBreak: Like = anyOf('\n\r');

/** Every other byte. */
export const isWithinLine: Like = noneOf('\n\r');

/**
 * Where the last line of `text` starts: just past its last break, or at its start where it has
 * none.
 */
export function lastLine(text: Uint8Array): number {
    return back(text, isWithinLine, text.length);
}

/** Where the first line from `from` on ends. The end of the text, where it does not. */
export function lineEnd(text: Uint8Array, from: number): number {
    return run(text, isWithinLine, from);
}

/**
 * The lines between `from` and `to`, without their breaks. Where `to` is before `from`, nothing is
 * between them, which is one empty line.
 */
export function* lines(text: Uint8Array, from: number, to: number): Generator<Range> {
    const piece = text.subarray(from, to);
    let start = 0;
    for (const [at, byte] of piece.entries()) {
        if (isBreak(byte)) {
            yield [from + start, from + at];
            start = at + 1;
        }
    }
    yield [from + start, from + piece.length];
}
