// A JSON value on one line of a log: no command, and the same value read back.
import { expect, test } from 'vitest';

import { inertJson, type Json } from '../src/index.ts';

test('a value is one line that starts no command and reads back as itself', () => {
    const value: Json = {
        '##[group]': ['::error::x\r\n::add-mask::s', 'a ##vso[task.complete]'],
        colour: '\u001b[31m\u007f\u009b2K',
        hidden: '#\u200b#[error]\u202e\u{e0041}',
        kept: 'é 中 "q" \\ : ::',
        lines: 'a\u2028b\u2029c\u0085d',
        numbers: [1, -2, 1.5, true, null, {}],
    };
    const line = inertJson(value);
    expect(JSON.parse(line)).toEqual(value);
    expect(line).not.toMatch(/[#\r\n\u2028\u2029\u0085\u200b\u202e]/u);
    expect(line).toContain('"kept":"é 中 \\"q\\" \\\\ : ::"');
    expect(line).toContain('\\u0023\\u200b\\u0023[error]\\u202e\\udb40\\udc41');
    expect(line).toContain('a\\u2028b\\u2029c\\u0085d');
    expect(line).toContain('\\u001b[31m\\u007f\\u009b2K');
});

test('a value that holds nothing a log acts on is written as JSON writes it', () => {
    for (const value of [null, '::add-mask::s', [1, 'a:b', { x: [] }]] as const) {
        expect(inertJson(value)).toBe(JSON.stringify(value));
    }
});
