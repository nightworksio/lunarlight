// Every vector, minted, read and checked through the wasm module, each reaching it rather than this
// package's own code; and a module that does not match refused, the package's own code answering in
// its place.
import { expect, test } from 'vitest';

import { built, counted, passing, reaching, versioned, without } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import { useWasm, whyNot } from '../src/index.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

const module = await built('token');

/** The cases a module answers: every one but a hash, which is the package's own to work out. */
const handed = () => cases().filter((vector) => !String(vector.input['kind']).startsWith('hash'));

test('every vector is answered through the module, and each reaches it', async () => {
    const count = counted(module);
    expect(await useWasm(count.module)).toBe(true);
    expect(handed().length).toBeGreaterThan(100);
    expect(await failures(handed(), reaching(count, answer))).toEqual([]);
});

test('a module that does not match is refused, and the own code answers instead', async () => {
    for (const refused of [versioned(module, '0.0.0-other'), without(module, 'codeHolds')]) {
        const count = counted(refused);
        expect(await useWasm(count.module)).toBe(false);
        expect(whyNot()).toBeDefined();
        expect(await failures(handed(), passing(count, answer))).toEqual([]);
    }
});
