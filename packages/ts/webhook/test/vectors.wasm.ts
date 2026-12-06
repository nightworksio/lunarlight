// Every vector, answered through the wasm module, and each of them reaching it. The package's own
// verifiers are replaced by ones that throw, so no case can be answered by them.
import { expect, test, vi } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { built, counted, reaching } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import { useWasm } from '../src/index.ts';
import { answer } from './answer.ts';

vi.mock('../src/verify.ts', () => ({
    verify: () => Promise.reject(new Error("the package's own verifier answered")),
}));
vi.mock('../src/openid.ts', () => ({
    verifyToken: () => Promise.reject(new Error("the package's own token verifier answered")),
}));
vi.mock('../src/verified.ts', () => ({
    once: () => Promise.reject(new Error("the package's own once answered")),
}));

test('every vector is answered through the module, and each reaches it', async () => {
    const count = counted(await built('webhook'));
    expect(await useWasm(count.module)).toBe(true);
    expect(await failures(vectorsOf('webhook'), reaching(count, answer))).toEqual([]);
});
