// An item pushed onto an array of a line for each: after the last item's line, whatever spaces, `,`
// and comment are on it.
import { expect, test } from 'vitest';

import { Toml, Value } from '../src/index.ts';

/** `text` with 2 pushed onto its array `a`. */
function pushed(text: string): string {
    const file = Toml.read(text);
    file.push(['a'], Value.integer(2n));
    return file.text;
}

test('an item goes on a line of its own after the line of the last', () => {
    for (const ending of ['\n', '\r\n']) {
        const array = (...lines: string[]): string => ['a = [', ...lines, ']', ''].join(ending);
        for (const [after, parted] of [
            ['', ','],
            [' \t', ', \t'],
            ['# one', ',# one'],
            [' \t# one, and more', ', \t# one, and more'],
        ] as const) {
            expect(pushed(array(`  1${after}`)), after).toBe(array(`  1${parted}`, '  2'));
        }
        for (const after of [',', ' \t,', ', \t', ',# one', ' ,\t # one, and more']) {
            expect(pushed(array(`  1${after}`)), after).toBe(array(`  1${after}`, '  2,'));
        }
    }
});

test('an array closed on the line of its last item has the item before its bracket', () => {
    expect(pushed('a = [\n  1]\n')).toBe('a = [\n  1,\n  2]\n');
    expect(pushed('a = [\n  1 ]')).toBe('a = [\n  1,\n  2 ]');
    expect(pushed('a = [\n  1, ]\n')).toBe('a = [\n  1,\n  2, ]\n');
});
