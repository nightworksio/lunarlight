// What the package hands the module, and how it reads the answers, with a module of its own making.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { Fault } from '@nightworksio/lunarlight-handoff';
import { afterEach, expect, test } from 'vitest';

import { StatementError, detect, read, useWasm, whyNot } from '../src/index.ts';
import { VERSION } from '../src/wasm.ts';
import { cases } from './workerd.ts';

afterEach(async () => {
    await useWasm(undefined);
});

const answered = { format: 'mt940', statements: [], checks: [] };

function fake(failure?: unknown) {
    const asked: unknown[] = [];
    const module = {
        versions: () => JSON.stringify({ statement: VERSION }),
        detect: (bytes: Uint8Array) => (bytes.length > 0 ? 'mt940' : undefined),
        readStatements: (bytes: Uint8Array, options: string) => {
            asked.push([bytes, JSON.parse(options)]);
            if (failure !== undefined) {
                throw failure as Error;
            }
            return JSON.stringify(answered);
        },
    };
    return { module, asked };
}

const failed = (kind: string, message: string, detail: Record<string, string> = {}) =>
    Object.assign(new Error(message), { kind, detail });

test('the version is the one of the package', () => {
    const manifest = JSON.parse(
        readFileSync(join(import.meta.dirname, '../package.json'), 'utf8'),
    ) as {
        version: string;
    };
    expect(VERSION).toBe(manifest.version);
});

test('without a module the own reader reads, and options it cannot take are a TypeError', () => {
    const file = new TextEncoder().encode(':20:1\n:25:NL00BANK0123456789\n:28C:1\n');
    expect(detect(file)).toBe('mt940');
    expect(detect(new Uint8Array([1]))).toBeNull();
    expect(read(file, { year: 2026 }).format).toBe('mt940');
    expect(read(file, { year: 2026, format: null }).format).toBe('mt940');
    expect(() => read(new Uint8Array([1]), { year: 2026 })).toThrow(StatementError);
    for (const year of [2026.5, 32_768, -32_769, Number.NaN, '2026', undefined]) {
        expect(() => read(file, { year } as never)).toThrow(
            new TypeError('the year is outside what a reader reads'),
        );
    }
    expect(read(file, { year: -32_768 }).format).toBe('mt940');
    expect(read(file, { year: 32_767 }).format).toBe('mt940');
    // The year is looked at first, and the format last.
    expect(() =>
        read(file, { year: 40_000, format: 'pdf' as never, limits: { width: -1 } as never }),
    ).toThrow(new TypeError('the year is outside what a reader reads'));
    expect(() =>
        read(file, { year: 2026, format: 'pdf' as never, limits: { width: -1 } as never }),
    ).toThrow(new TypeError('a limit is a whole number of zero or more'));
    expect(() => read(file, { year: 2026, format: 'pdf' as never })).toThrow(
        new TypeError('there is no format "pdf"'),
    );
    expect(() => read(file, { year: 2026, format: 'MT940' as never })).toThrow(
        new TypeError('there is no format "MT940"; did you mean "mt940"?'),
    );
    expect(() => read(file, { year: 2026, limits: { width: 1 } as never })).toThrow(
        new TypeError('there is no limit "width"'),
    );
    // Its value is looked at before its name, and one that is left out is the reader's own.
    expect(() => read(file, { year: 2026, limits: { width: -1 } as never })).toThrow(
        new TypeError('a limit is a whole number of zero or more'),
    );
    expect(
        read(file, { year: 2026, limits: { width: undefined, depth: undefined } as never }).format,
    ).toBe('mt940');
    for (const limit of [-1, 1.5, Number.POSITIVE_INFINITY, 2 ** 63, '1', null, true]) {
        expect(() => read(file, { year: 2026, limits: { depth: limit as never } })).toThrow(
            new TypeError('a limit is a whole number of zero or more'),
        );
    }
    expect(read(file, { year: 2026, limits: { depth: 0, bytes: 2 ** 62 } }).format).toBe('mt940');
    expect(() => read(file, { year: 2026, limits: { bytes: 4 } })).toThrow(
        expect.objectContaining({ kind: 'too_large' }),
    );
    expect(cases().length).toBeGreaterThan(0);
});

test('a file is handed over with its options, and the answer read', async () => {
    const { module, asked } = fake();
    expect(await useWasm(Promise.resolve(module))).toBe(true);
    const bytes = new Uint8Array([1]);
    expect(detect(bytes)).toBe('mt940');
    expect(detect(new Uint8Array())).toBeNull();
    expect(read(bytes, { year: 2026 })).toEqual(answered);
    read(bytes, {
        format: 'coda',
        year: 2026,
        limits: { bytes: 1, line: 2, lines: 3, field: 4, entries: 5, depth: 6, more: 7 } as never,
        more: 1,
    } as never);
    expect(asked).toEqual([
        [bytes, { year: 2026 }],
        [
            bytes,
            {
                format: 'coda',
                year: 2026,
                limits: { bytes: 1, line: 2, lines: 3, field: 4, entries: 5, depth: 6, more: 7 },
            },
        ],
    ]);
});

test('a refusal is a StatementError of its kind, and a request that cannot be read a TypeError', async () => {
    const thrown = async (failure: unknown) => {
        await useWasm(fake(failure).module);
        try {
            read(new Uint8Array(), { year: 2026 });
        } catch (error) {
            return error;
        }
        throw new Error('nothing was thrown');
    };
    const refused = await thrown(
        failed('too_large', 'the file is larger than 8 bytes', { limit: '8' }),
    );
    expect(refused).toBeInstanceOf(StatementError);
    expect(refused).toMatchObject({
        kind: 'too_large',
        name: 'StatementError',
        message: 'the file is larger than 8 bytes',
    });
    expect(JSON.stringify((refused as StatementError).said)).toBe(
        '{"id":"statement.kind.too_large","arguments":{"limit":8}}',
    );
    const unknown = failed('torn', 'the file is torn');
    expect(await thrown(unknown)).toBe(unknown);
    const typed = await thrown(failed('request', 'there is no format "pdf"'));
    expect(typed).toBeInstanceOf(TypeError);
    expect((typed as Error).message).toBe('there is no format "pdf"');
    const broken = new RangeError('out of memory');
    expect(await thrown(broken)).toBe(broken);
    expect(await thrown(null)).toBeNull();
});

test('a module that does not match is refused, and the last one given decides', async () => {
    const { module } = fake();
    for (const given of [
        { ...module, versions: () => JSON.stringify({ statement: '0.0.0-other' }) },
        { ...module, versions: () => 'null' },
        { ...module, versions: () => '{' },
        { ...module, detect: undefined },
        { ...module, readStatements: undefined },
        { ...module, versions: undefined },
        Promise.reject(new Error('no such module')),
        null,
    ]) {
        expect(await useWasm(module)).toBe(true);
        expect(await useWasm(given)).toBe(false);
        expect(detect(new Uint8Array([1]))).toBeNull();
    }
});

test('a refusal says why, and the call made last decides whichever settles first', async () => {
    const { module } = fake();
    expect(whyNot()).toBe('what was given is no module');
    const other = { ...module, versions: () => JSON.stringify({ statement: '0.0.0-other' }) };
    expect(await useWasm(other)).toBe(false);
    const why = `the module carries statement 0.0.0-other, and this package is ${VERSION}`;
    expect(whyNot()).toBe(why);
    expect(detect(new Uint8Array([1]))).toBeNull();
    for (const name of ['detect', 'readStatements']) {
        expect(await useWasm({ ...module, [name]: undefined })).toBe(false);
        expect(whyNot()).toBe(
            `the module exports no ${name}: it is not started, or was built without statement`,
        );
    }
    let settle: (module: unknown) => void = () => undefined;
    const slow = new Promise((resolve) => {
        settle = resolve;
    });
    const [early, late] = [useWasm(slow), useWasm(module)];
    expect(await late).toBe(true);
    settle(undefined);
    expect(await early).toBe(false);
    expect(whyNot()).toBeUndefined();
    expect(detect(new Uint8Array([1]))).toBe('mt940');
});

test('a module that broke off reads nothing more', async () => {
    const { module, asked } = fake();
    await useWasm({
        ...module,
        detect: () => {
            throw Object.assign(new Error('unreachable'), { name: 'RuntimeError' });
        },
    });
    expect(read(new Uint8Array([1]), { year: 2026 })).toEqual(answered);
    expect(() => detect(new Uint8Array([1]))).toThrow(Fault);
    expect(() => read(new Uint8Array([1]), { year: 2026 })).toThrow(Fault);
    expect(asked).toHaveLength(1);
    expect(whyNot()).toContain('the module broke off');
});
