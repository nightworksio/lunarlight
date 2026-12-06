// Every vector, answered through the wasm module, and each of them reaching it. The package's own
// engine is replaced by one that throws, so no case can be answered by it.
import { expect, test, vi } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { built, counted, reaching } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import { useWasm } from '../src/index.ts';
import { answer } from './answer.ts';

vi.mock('../src/own.ts', () => ({
    Own: function Own() {
        throw new Error("the package's own engine answered");
    },
}));

test('every vector is answered through the module, and each reaches it', async () => {
    const count = counted(await built('redact'));
    expect(await useWasm(count.module)).toBe(true);
    expect(await failures(vectorsOf('redact'), reaching(count, answer))).toEqual([]);
});
