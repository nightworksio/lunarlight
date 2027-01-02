// The characters `debugQuoted` writes as their escape: the copy of the unicode crate's table held to
// its file, and each end of every run of it to what a text of that one character is quoted as.
import { expect, test } from 'vitest';

import { runsOf, source, tables } from '../../tools/files.ts';
import { ESCAPED } from '../src/escaped.ts';
import { debugQuoted } from '../src/index.ts';

/** The characters `debugQuoted` writes by a rule of their own, before the table is asked. */
const OWN = new Set([0x00, 0x09, 0x0a, 0x0d, 0x22, 0x5c]);

test("the table of what is escaped is the unicode crate's file, of its one version", () => {
    expect(ESCAPED).toBe(source('crates/lunarlight-unicode/data/escaped.txt'));
    expect(ESCAPED.split('\n')[0]).toBe(`escaped unicode ${String(tables('unicode')['UNICODE'])}`);
});

test('a character at each end of every run is escaped, and one beside a run is not', () => {
    const runs = runsOf(ESCAPED);
    const held = (code: number): boolean =>
        runs.some(([first, last]) => first <= code && code <= last);
    let checked = 0;
    for (const [first, last] of runs) {
        for (const code of [first - 1, first, last, last + 1]) {
            // Half a character is U+FFFD before anything is asked of it.
            const half = code >= 0xd800 && code <= 0xdfff;
            if (code < 0 || code > 0x10ffff || half || OWN.has(code)) {
                continue;
            }
            const character = String.fromCodePoint(code);
            const quoted = held(code) ? String.raw`\u{${code.toString(16)}}` : character;
            expect(debugQuoted(character), code.toString(16)).toBe(`"${quoted}"`);
            checked += 1;
        }
    }
    expect(checked).toBeGreaterThan(3_000);
    // The space U+0020 is printed, and every other space is not.
    expect([held(0x20), held(0xa0), held(0x3000)]).toEqual([false, true, true]);
});
