import { readFileSync } from 'node:fs';

import { expect, test } from 'vitest';

import { Redactor } from '../src/index.ts';
import { RULES, answered, digest, inputs } from './rust/inputs.ts';

const expected = JSON.parse(
    readFileSync(new URL('rust/expected.json', import.meta.url), 'utf8'),
) as string[];

test('what the Rust crate answers, this package answers', () => {
    const redactors = {
        standard: new Redactor(RULES.standard),
        settings: new Redactor(RULES.settings),
        odd: new Redactor(RULES.odd),
    };
    const given = inputs();
    expect(given).toHaveLength(expected.length);
    const differ = given.filter((input, at) => digest(answered(redactors, input)) !== expected[at]);
    expect(differ).toEqual([]);
});
