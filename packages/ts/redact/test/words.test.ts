// What a word of a line is read as, which the lists of words it is looked up in are written in.
import { expect, test } from 'vitest';

import { LOOK } from '../src/scan.ts';
import { word } from '../src/values.ts';
import { utf8 } from './texts.ts';

test('a word is read in lower case, and one longer than any word is nothing', () => {
    const line = utf8(`x${'Ab'.repeat(LOOK)}`);
    expect(word(line, [1, 1 + LOOK])).toBe('ab'.repeat(LOOK / 2));
    expect(word(line, [1, 2 + LOOK])).toBe('');
    expect(word(line, [0, 1])).toBe('x');
});
