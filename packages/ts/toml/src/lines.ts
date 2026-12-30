// A file held to its bounds, as the Rust crate holds one: a line ends at `\n`, and a text that ends
// in a line end has no empty line after it.

import { bytesBefore, first, longerThan, placed, utf8 } from '@nightworksio/lunarlight-shared';

import { TomlError } from './error.ts';
import type { Bounds } from './limits.ts';

/**
 * Holds `text` to `limits`: its bytes of UTF-8, and every line of it that holds a character, its
 * line end among them.
 *
 * @throws {TomlError} `too_large` for a text past the limits, at the byte the bound is, and
 * `too_many_lines` at the first line past them
 */
export function bounded(text: string, limits: Bounds): void {
    const bytes = limits.mostBytes();
    // A text past the bound is not encoded whole: each character is at least one byte, so the byte
    // at the bound is within one character more than the bound counts bytes.
    if (longerThan(text, bytes)) {
        throw new TomlError('too_large', placed(utf8(first(text, bytes + 1)), bytes, bytes));
    }
    const most = limits.mostLines();
    let lines = 0;
    let start = 0;
    while (start < text.length) {
        if (lines === most) {
            throw new TomlError(
                'too_many_lines',
                placed(utf8(text), bytesBefore(text, start), most),
            );
        }
        const feed = text.indexOf('\n', start);
        start = feed < 0 ? text.length : feed + 1;
        lines += 1;
    }
}
