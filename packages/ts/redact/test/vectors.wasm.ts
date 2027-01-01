// Every vector, answered through the wasm module, and each of them reaching it. The package's own
// code is replaced by code that throws, so no case can be answered by it: the redactor, the gate,
// the spellings, the names and the comparison by shape alike.
import { expect, test, vi } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { built, counted, reaching } from '../../tools/module.ts';
import { type Vector, failures } from '../../tools/vectors.ts';
import { useWasm } from '../src/index.ts';
import { answer } from './answer.ts';

/** What stands for a part of the package's own code. */
function refused(): never {
    throw new Error("the package's own code answered");
}

vi.mock('../src/own.ts', () => ({ Own: refused }));
vi.mock('../src/layers.ts', async (original) => ({
    ...(await original<object>()),
    Layers: refused,
}));
vi.mock('../src/comparison.ts', async (original) => ({
    ...(await original<object>()),
    Comparison: refused,
}));
vi.mock('../src/spelled.ts', async (original) => ({
    ...(await original<object>()),
    written: refused,
    texts: refused,
}));
vi.mock('../src/keys.ts', async (original) => ({
    ...(await original<object>()),
    position: refused,
}));
vi.mock('../src/referenced.ts', async (original) => ({
    ...(await original<object>()),
    isReferenceName: refused,
}));

test('every vector is answered through the module, and each reaches it', async () => {
    const count = counted(await built('redact'));
    expect(await useWasm(count.module)).toBe(true);
    // Which values are too short to look for is told before an engine is asked, whichever it is.
    const told = ({ input }: Vector) => 'left_out' in input;
    const all = vectorsOf('redact');
    expect(
        await failures(
            all.filter((one) => !told(one)),
            reaching(count, answer),
        ),
    ).toEqual([]);
    expect(await failures(all.filter(told), answer)).toEqual([]);
});
