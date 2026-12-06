// A module that does not match the package is refused, and the package's own code answers every
// vector without calling into it.
import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { built, counted, passing, versioned, without } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import { useWasm } from '../src/index.ts';
import { answer } from './answer.ts';

const module = await built('redact');

test('a module of another version is refused, and every vector is answered without it', async () => {
    const count = counted(versioned(module, '0.0.0-other'));
    expect(await useWasm(count.module)).toBe(false);
    expect(await failures(vectorsOf('redact'), passing(count, answer))).toEqual([]);
});

test('a module without the redactor, or none at all, is refused', async () => {
    expect(await useWasm(without(module, 'Redactor'))).toBe(false);
    expect(await useWasm(without(module, 'versions'))).toBe(false);
    expect(await useWasm(Promise.reject(new Error('no such module')))).toBe(false);
    expect(await useWasm(undefined)).toBe(false);
    expect(await useWasm(module)).toBe(true);
    expect(await useWasm({})).toBe(false);
});
