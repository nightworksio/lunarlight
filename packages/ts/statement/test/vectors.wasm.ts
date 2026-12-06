// Every vector, answered through the wasm module, and each of them reaching it: the package has no
// reader of its own to answer instead.
import { globSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test } from 'vitest';

import { repository } from '../../tools/files.ts';
import { built, counted, reaching, versioned, without } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import { detect, useWasm } from '../src/index.ts';
import { answer } from './answer.ts';
import { held } from './files.ts';

const module = await built('statement');
const { vectors, read } = held();

test('every vector is answered through the module, and each reaches it', async () => {
    const count = counted(module);
    expect(await useWasm(count.module)).toBe(true);
    expect(await failures(vectors, reaching(count, answer))).toEqual([]);
});

test('every file is read by a vector', () => {
    const files = globSync('**/*', { cwd: join(repository, 'vectors/statement') }).filter(
        (path) => /\.[a-z0-9]+$/.test(path) && !path.endsWith('.json') && !path.endsWith('.md'),
    );
    expect(files.filter((path) => !read.has(path))).toEqual([]);
});

test('a module that does not match is refused, and nothing is read without one', async () => {
    for (const refused of [
        versioned(module, '0.0.0-other'),
        without(module, 'readStatements'),
        await built('redact'),
    ]) {
        expect(await useWasm(refused)).toBe(false);
        expect(() => detect(new Uint8Array())).toThrow('hand it to useWasm first');
    }
});
