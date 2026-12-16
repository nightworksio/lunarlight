import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { HEADER, NAMESPACE, ROOT } from '../src/generate/file.ts';
import { CASINGS, indentOf, LANGUAGES, PLACES } from '../src/index.ts';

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
