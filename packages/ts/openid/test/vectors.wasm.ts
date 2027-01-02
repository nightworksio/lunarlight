// Every vector, checked through the wasm module, each reaching it rather than this package's own
// code, whose check and screen are replaced by ones that throw.
import { expect, test, vi } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { built, counted, reaching } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import { useWasm, whyNot } from '../src/index.ts';
import { answer, places } from './answer.ts';

vi.mock('../src/rules.ts', async (original) => ({
    ...(await original<typeof import('../src/rules.ts')>()),
    checkIdToken: () => Promise.reject(new Error("the package's own check answered")),
    screenIdToken: () => {
        throw new Error("the package's own screen answered");
    },
}));

const module = await built('openid');

test('every vector is answered through the module, and each reaches it', async () => {
    const count = counted(module);
    expect(await useWasm(count.module)).toBe(true);
    expect(whyNot()).toBeUndefined();
    expect(await failures(vectorsOf('openid'), reaching(count, answer), places)).toEqual([]);
});
