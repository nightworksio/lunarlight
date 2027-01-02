// Every package that hands its work to the wasm module offers it the same way, so that a program
// which hands the module to several, or requires it of them, writes one line for each.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test } from 'vitest';

import { ModuleRequired } from '../handoff/src/index.ts';
import { ENGINES } from './engines.ts';
import { components } from './files.ts';

/** The `package.json` of the package of `component`. */
function manifest(component: string): {
    readonly version: string;
    readonly dependencies?: Readonly<Record<string, string>>;
} {
    const path = join(import.meta.dirname, '..', component, 'package.json');
    return JSON.parse(readFileSync(path, 'utf8')) as ReturnType<typeof manifest>;
}

const handing = components.filter(
    (one) => manifest(one).dependencies?.['@nightworksio/lunarlight-handoff'] !== undefined,
);

test('the packages that hand their work over are found', () => {
    expect(handing).toEqual(expect.arrayContaining([...ENGINES]));
    expect(handing).not.toContain('handoff');
});

test.each(handing)('the package of %s takes a module as every other does', async (component) => {
    const entry = (await import(`../${component}/src/index.ts`)) as Readonly<
        Record<string, unknown>
    >;
    expect(entry['VERSION']).toBe(manifest(component).version);
    expect(entry['ModuleRequired']).toBe(ModuleRequired);
    for (const name of ['useWasm', 'requireWasm', 'whyNot']) {
        expect(typeof entry[name], name).toBe('function');
    }
    expect((entry['whyNot'] as () => unknown)()).toBe('no module was given');
});
