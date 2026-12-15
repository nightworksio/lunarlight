// JSON on one line of a log: no command, the same value read back, and each number as it was written.
import { expect, test } from 'vitest';

import { Limits } from '@nightworksio/lunarlight-json';

import { inertJson } from '../src/index.ts';

test('a text is one line that starts no command and reads back as itself', () => {
    const text = [
        '{',
        '  "##[group]": ["::error::x\\r\\n::add-mask::s", "a ##vso[task.complete]"],',
        '\t"colour": "\\u001b[31m\u007f\u009b2K",',
        '  "hidden": "#\u200b#[error]\u202e\u{e0041}",',
        '  "lines": "a\u2028b\u2029c\u0085d",',
        '  "kept": "é 中 \\"q\\" \\\\ : :: \\u0041",',
        '  "numbers": [1.0, -0, 1e21, 18446744073709551616, true, null, {}]',
        '}',
    ].join('\r\n');
    const line = inertJson(text) ?? '';
    expect(JSON.parse(line)).toEqual(JSON.parse(text));
    expect(line).not.toMatch(/[#\r\n\t\u2028\u2029\u0085\u200b\u202e]/u);
    expect(line).toContain('"kept":"é 中 \\"q\\" \\\\ : :: \\u0041"');
    expect(line).toContain('\\u0023\\u200b\\u0023[error]\\u202e\\udb40\\udc41');
    expect(line).toContain('a\\u2028b\\u2029c\\u0085d');
    expect(line).toContain('\\u001b[31m\\u007f\\u009b2K');
    expect(line).toContain('[1.0,-0,1e21,18446744073709551616,true,null,{}]');
});

test('an escaped quote or backslash ends no string', () => {
    // Read as the end of its string, the quote would leave the space after it dropped and the `#`
    // after that unescaped.
    expect(inertJson('["a\\" #b", "c\\\\", "d #"]')).toBe('["a\\" \\u0023b","c\\\\","d \\u0023"]');
});

test('what is no JSON is written as nothing', () => {
    for (const refused of ['', '{', '[1,]', '#', '{"a":1}x', '"\u0001"']) {
        expect(inertJson(refused)).toBeUndefined();
    }
    expect(inertJson(' "::add-mask::s" ')).toBe('"::add-mask::s"');
});

test("JSON past the default limits is written within a caller's", () => {
    const text = `{"note": "##vso[x]",${' '.repeat(1024 * 1024)}"n": 1}`;
    expect(inertJson(text)).toBeUndefined();
    expect(inertJson(text, new Limits(2 * 1024 * 1024))).toBe(
        '{"note":"\\u0023\\u0023vso[x]","n":1}',
    );
    expect(inertJson('[[1]]', new Limits().depth(1))).toBeUndefined();
    expect(inertJson('[1]', new Limits().depth(1))).toBe('[1]');
});
