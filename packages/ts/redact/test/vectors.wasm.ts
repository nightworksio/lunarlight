// Every vector, answered through the wasm module, and each of them reaching it. The package's own
// engine is replaced by one that throws, so no case can be answered by it. A spelling, a comparison
// by shape and a gate that is handed a text are the package's own code wherever the module is in
// use, and are answered without reaching it.
import { expect, test, vi } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { built, counted, passing, reaching } from '../../tools/module.ts';
import { type Fields, failures } from '../../tools/vectors.ts';
import { useWasm } from '../src/index.ts';
import { answer } from './answer.ts';

vi.mock('../src/own.ts', () => ({
    Own: function Own() {
        throw new Error("the package's own engine answered");
    },
}));

/** Whether the package's own code answers `input` alone, whichever engine is in use. */
function alone(input: Fields): boolean {
    return 'spell' in input || 'alike' in input || ('gate' in input && !('redacted' in input));
}

test('every vector is answered through the module, and each reaches it', async () => {
    const count = counted(await built('redact'));
    expect(await useWasm(count.module)).toBe(true);
    const vectors = vectorsOf('redact');
    const [own, engine] = [
        vectors.filter(({ input }) => alone(input)),
        vectors.filter(({ input }) => !alone(input)),
    ];
    expect(await failures(engine, reaching(count, answer))).toEqual([]);
    expect(await failures(own, passing(count, answer))).toEqual([]);
});
