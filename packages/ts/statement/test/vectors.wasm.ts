// Every vector, answered through the wasm module, and each of them reaching it rather than this
// package's own reader.
import { globSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test } from 'vitest';

import { repository } from '../../tools/files.ts';
import { built, counted, reaching, versioned, without } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import { type Options, StatementError, detect, read as reading, useWasm } from '../src/index.ts';
import { answer } from './answer.ts';
import { held } from './files.ts';

const module = await built('statement');
const { vectors, read } = held();

test('every vector is answered through the module, and each reaches it', async () => {
    const count = counted(module);
    expect(await useWasm(count.module)).toBe(true);
    expect(await failures(vectors, reaching(count, answer))).toEqual([]);
});

test('a year or a ceiling the vectors cannot hold is refused by the module in the same words', async () => {
    expect(await useWasm(module)).toBe(true);
    const refused = (options: unknown) => {
        try {
            reading(new Uint8Array(), options as Options);
        } catch (error) {
            if (error instanceof StatementError) {
                return null;
            }
            return error instanceof TypeError ? error.message : error;
        }
        throw new Error('an empty file is read');
    };
    for (const year of ['2026', undefined, Number.NaN, 2026.5]) {
        expect(refused({ year })).toBe('the year is outside what a reader reads');
    }
    for (const depth of [Number.NaN, Number.POSITIVE_INFINITY, 2 ** 63, -0.5]) {
        expect(refused({ year: 2026, ceilings: { depth } })).toBe(
            'a ceiling is a whole number of zero or more',
        );
    }
    expect(refused({ year: 2026, ceilings: { depth: 2 ** 62, line: undefined } })).toBeNull();
});

test('every file is read by a vector', () => {
    const files = globSync('**/*', { cwd: join(repository, 'vectors/statement') }).filter(
        (path) => /\.[a-z0-9]+$/.test(path) && !path.endsWith('.json') && !path.endsWith('.md'),
    );
    expect(files.filter((path) => !read.has(path))).toEqual([]);
});

test('a module that does not match is refused, and the own reader reads instead', async () => {
    for (const refused of [
        versioned(module, '0.0.0-other'),
        without(module, 'readStatements'),
        await built('redact'),
    ]) {
        expect(await useWasm(refused)).toBe(false);
        expect(detect(new Uint8Array())).toBeNull();
    }
});
