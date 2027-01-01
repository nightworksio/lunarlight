// Every vector, minted, read and checked through the wasm module, each reaching it rather than this
// package's own code; and a module that does not match refused, the package's own code answering in
// its place.
import { expect, test } from 'vitest';

import { built, counted, passing, reaching, versioned, without } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import { useWasm, whyNot } from '../src/index.ts';
import { answer } from './answer.ts';
import { handing } from './cases.ts';

const module = await built('token');

test('every vector is answered through the module, and each reaches it', async () => {
    const count = counted(module);
    expect(await useWasm(count.module)).toBe(true);
    expect(handing().length).toBeGreaterThan(100);
    expect(await failures(handing(), reaching(count, answer))).toEqual([]);
});

test('a module that does not match is refused, and the own code answers instead', async () => {
    for (const refused of [versioned(module, '0.0.0-other'), without(module, 'codeHolds')]) {
        const count = counted(refused);
        expect(await useWasm(count.module)).toBe(false);
        expect(whyNot()).toBeDefined();
        expect(await failures(handing(), passing(count, answer))).toEqual([]);
    }
});
