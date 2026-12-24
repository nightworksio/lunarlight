// The classes a word is read by are the crate's tables: each copy is its file, of the one version
// of Unicode, and a name and a word of a sentence are told by them at each end of every run, where
// the engine's own classes would answer by the Unicode it was built with.
import { expect, test } from 'vitest';

import { runsOf, source, tables } from '../../tools/files.ts';
import { ALPHABETIC, LOWERCASE, NUMERIC } from '../src/data.ts';
import { namesAField, readsAsName } from '../src/login.ts';

test("each table is the crate's file, of the one version of Unicode, and what the crate reads a word by", () => {
    const version = String(tables('unicode')['UNICODE']);
    expect(tables('secret')['UNICODE_VERSION']).toBe(version);
    const copies: readonly (readonly [string, string, string])[] = [
        ['alphabetic', ALPHABETIC, 'ALPHABETIC'],
        ['lowercase', LOWERCASE, 'LOWERCASE'],
        ['numeric', NUMERIC, 'NUMERIC'],
    ];
    const written = (code: number): string => code.toString(16).toUpperCase().padStart(4, '0');
    for (const [name, copy, key] of copies) {
        expect(copy, name).toBe(source(`crates/lunarlight-unicode/data/${name}.txt`));
        expect(copy.split('\n')[0]).toBe(`${name} unicode ${version}`);
        // The ranges the Rust crate writes for its twins, from the same tables.
        const ranges = runsOf(copy).map(([first, last]) => `${written(first)}..${written(last)}`);
        expect(ranges, name).toEqual(tables('secret')[key]);
    }
});

test('a name is letters and numbers as the tables have them, at each end of every run', () => {
    const runs = [...runsOf(ALPHABETIC), ...runsOf(NUMERIC)];
    expect(runs).toHaveLength(761 + 146);
    const held = (code: number): boolean =>
        runs.some(([first, last]) => first <= code && code <= last);
    for (const [first, last] of runs) {
        for (const code of [first - 1, first, last, last + 1]) {
            const character = String.fromCodePoint(code);
            const named = held(code) || '_.-'.includes(character);
            expect(readsAsName(character), code.toString(16)).toBe(named);
            expect(readsAsName(`a${character}9`), code.toString(16)).toBe(named);
        }
    }
    const cases: readonly (readonly [string, boolean])[] = [
        ['api_key', true],
        ['X-Api.Key9', true],
        ['caf\u{e9}', true],
        ['\u{661}\u{2160}', true],
        ['\u{1d400}', true],
        ['', false],
        ['a b', false],
        ['a:b', false],
        ['a\u{301}', false],
        ['a\u{2026}', false],
        ['a\u{a0}', false],
    ];
    for (const [text, named] of cases) {
        expect(readsAsName(text), text).toBe(named);
    }
});

test('a word of a sentence is a letter and then small letters, as the tables have them', () => {
    const letters = runsOf(ALPHABETIC);
    const small = runsOf(LOWERCASE);
    expect(small).toHaveLength(677);
    const held = (runs: readonly (readonly [number, number])[], code: number): boolean =>
        runs.some(([first, last]) => first <= code && code <= last);
    for (const [first, last] of letters) {
        for (const code of [first - 1, first, last, last + 1]) {
            const word = String.fromCodePoint(code);
            expect(namesAField(word), code.toString(16)).toBe(!held(letters, code));
        }
    }
    for (const [first, last] of small) {
        for (const code of [first - 1, first, last, last + 1]) {
            const word = `A${String.fromCodePoint(code)}`;
            expect(namesAField(word), code.toString(16)).toBe(!held(small, code));
        }
        // Every small letter is alphabetic, so the class of them alone is the letters after the
        // first.
        for (let code = first; code <= last; code += 1) {
            expect(held(letters, code), code.toString(16)).toBe(true);
        }
    }
    const cases: readonly (readonly [string, boolean])[] = [
        ['key', false],
        ['Key', false],
        ['\u{e9}t\u{e9}', false],
        ['\u{c9}t\u{e9}', false],
        ['\u{540d}', false],
        ['apiKey', true],
        ['KEY', true],
        ['api_key', true],
        ['\u{e9}T', true],
        ['k9', true],
        ['\u{661}', true],
        ['\u{540d}\u{524d}', true],
    ];
    for (const [word, field] of cases) {
        expect(namesAField(word), word).toBe(field);
    }
});
