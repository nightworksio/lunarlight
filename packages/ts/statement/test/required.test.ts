// A module required: the package's own reader never reads in its place. The requirement stays for as
// long as the package is loaded, so these run in a file of their own, in the order written.
import { expect, test } from 'vitest';

import { ModuleRequired, VERSION, detect, read, requireWasm, useWasm } from '../src/index.ts';

const FILE = new TextEncoder().encode(':20:1\n:25:NL00BANK0123456789\n:28C:1\n');
const answered = { format: 'coda', statements: [], checks: [] };

/** A module that carries the reader at `version`, and finds every file to be in one format. */
const module = (version: string) => ({
    versions: () => JSON.stringify({ statement: version }),
    detect: () => 'coda',
    readStatements: () => JSON.stringify(answered),
});

test('a module that is refused where one is required is thrown at, and so is every call', async () => {
    await expect(requireWasm(module('0.0.0-other'))).rejects.toThrow(ModuleRequired);
    expect(() => detect(FILE)).toThrow('the module is required for statement');
    expect(() => read(FILE, { year: 2026 })).toThrow(ModuleRequired);
});

test('a module that is taken reads, and the requirement stays where none is given after', async () => {
    expect(await useWasm(module(VERSION), { required: true })).toBe(true);
    expect([detect(FILE), read(FILE, { year: 2026 })]).toEqual(['coda', answered]);
    expect(await useWasm(undefined)).toBe(false);
    expect(() => detect(FILE)).toThrow(ModuleRequired);
    expect(() => read(FILE, { year: 2026 })).toThrow(ModuleRequired);
});
