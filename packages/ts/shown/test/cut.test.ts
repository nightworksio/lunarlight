// Where a value is cut: what is kept of its start and its end, and how far it is read for that.
import { expect, test } from 'vitest';

import { shownWithin, wrapped } from '../src/index.ts';

test('nothing of the end is kept where the end is cut', () => {
    // A mark after an escape takes no column of its own, so it would fit an end of none.
    const marked = 'abc\u001b\u0301';
    expect(shownWithin(marked, 3)).toBe('ab\u2026');
    expect(shownWithin(marked, 3, { middle: true })).toBe('a\u2026\u0301');
    expect(shownWithin(marked, 9)).toBe(marked.replace('\u001b', String.raw`\u{1b}`));
});

test('what a cut keeps is its start as far as it fits, and no piece after one that does not', () => {
    // A character of two columns does not fit the one left, and the letter after it is not taken.
    expect(shownWithin('a\u540dbcd', 3)).toBe('a\u2026');
    expect(shownWithin('a\u540dbcd', 4)).toBe('a\u540d\u2026');
    expect(shownWithin('abcdef', 5, { mark: '\u540d.' })).toBe('ab\u540d.');
    expect(shownWithin('abcdef', 2, { mark: '\u540d.' })).toBe('\u540d');
    expect(shownWithin('abcdef', 1, { mark: '\u540d.' })).toBe('a');
    expect(shownWithin('abcdef', 4, { middle: true })).toBe('ab\u2026f');
});

test('a count of columns that is none is named', () => {
    const refused = new RangeError('a count of columns is a whole number from 0, not -1');
    expect(() => shownWithin('value', -1)).toThrow(refused);
    expect(() => wrapped('value', -1)).toThrow(refused);
});
