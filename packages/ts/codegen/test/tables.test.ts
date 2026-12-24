import { expect, test } from 'vitest';

import { source, tables } from '../../tools/files.ts';
import { MARKS } from '../src/data.ts';
import { HEADER, NAMESPACE, ROOT } from '../src/generate/file.ts';
import { CASINGS, indentOf, LANGUAGES, PLACES, reserved, Scope } from '../src/index.ts';

test("the constants are the crate's", () => {
    const table = tables('codegen');
    expect(table['LANGUAGES']).toEqual(LANGUAGES);
    expect(table['CASINGS']).toEqual(CASINGS);
    expect(table['PLACES']).toEqual(PLACES);
    expect(table['INDENTS']).toEqual(
        Object.fromEntries(LANGUAGES.map((language) => [language, indentOf(language)])),
    );
    expect(table['HEADER']).toBe(HEADER);
    expect(table['ROOT']).toBe(ROOT);
    expect(table['NAMESPACE']).toBe(NAMESPACE);
});

test("the marks are the crate's table, of the one version of Unicode", () => {
    expect(MARKS).toBe(source('crates/lunarlight-unicode/data/marks.txt'));
    const version = String(tables('unicode')['UNICODE']);
    expect(MARKS.split('\n')[0]).toBe(`marks unicode ${version}`);
});

test("the words each language keeps are the crate's", () => {
    const kept = Object.fromEntries(
        LANGUAGES.map((language) => [
            language,
            Object.fromEntries(PLACES.map((place) => [place, reserved(language, place)])),
        ]),
    );
    expect(tables('codegen')['RESERVED']).toEqual(kept);
});

test("what a scope holds, and where it folds case, are the crate's", () => {
    const folded = LANGUAGES.flatMap((language) =>
        PLACES.filter((place) => new Scope(language, place).folds).map((place) => [
            language,
            place,
        ]),
    );
    expect(tables('codegen')['SCOPE']).toEqual({
        NAMES: Scope.NAMES,
        LENGTH: Scope.LENGTH,
        FOLDED: folded,
    });
});
