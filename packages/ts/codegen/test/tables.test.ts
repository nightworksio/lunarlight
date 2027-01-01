import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { HEADER, NAMESPACE, ROOT } from '../src/generate/file.ts';
import { widthOf } from '../src/generate/width.ts';
import { GENERATED, indentOf, LANGUAGES, PLACES, reserved, Scope, WIDTHS } from '../src/index.ts';

test("the constants are the crate's", () => {
    const table = tables('codegen');
    expect(table['LANGUAGES']).toEqual(LANGUAGES);
    expect(table['GENERATED']).toEqual(GENERATED);
    expect(table['PLACES']).toEqual(PLACES);
    expect(table['INDENTS']).toEqual(
        Object.fromEntries(LANGUAGES.map((language) => [language, indentOf(language)])),
    );
    expect(table['HEADER']).toBe(HEADER);
    expect(table['ROOT']).toBe(ROOT);
    expect(table['NAMESPACE']).toBe(NAMESPACE);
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

test("the width each format of a whole number names is the crate's", () => {
    const widths = tables('codegen')['WIDTHS'] as [string, string][];
    expect(WIDTHS).toEqual(widths);
    expect(widths.map(([format]) => widthOf(format))).toEqual(widths.map(([, held]) => held));
    // A format that names none of them, or none at all, is 64 bits with a sign.
    for (const other of [undefined, 'uint128', 'Int8', '']) {
        expect(widthOf(other)).toBe('i64');
    }
});
