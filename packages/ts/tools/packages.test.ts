// A package needs only the components below it (AGENTS.md, rule 1), as its `package.json` says.
//
// Each package's dependencies are judged against the table that places every component in its
// layer, `crates/lunarlight-arch/src/table.rs`, read here as PHP's `PackagesTest` reads it: the
// order of the variants of `Layer`, and the row that places each crate. A package may need a
// component in a lower layer, and the packages that are no component and have no crate, which
// every package may need, at the version of the workspace. An adapter is in the layer of the
// component it carries out, and needs that component. Nothing from outside Lunarlight is needed
// when a package runs: what it is built and tested with is the root's.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test } from 'vitest';

import { components, source } from './files.ts';

const here = join(import.meta.dirname, '..');

/** The file that places every component in its layer (SPEC 2.2), lowest first. */
const LAYERS = 'crates/lunarlight-arch/src/table.rs';

/** The rows of the table, which place each crate, kept in a file of their own. */
const ROWS = 'crates/lunarlight-arch/src/table/rows.rs';

/**
 * The packages that are no component and have no crate: what the packages share among themselves
 * and promise nobody else. Each needs nothing, and any package may need it.
 */
const BELOW_EVERY_LAYER = ['bytes', 'handoff'];

/** The version every package of the workspace is needed at. */
const WORKSPACE = 'workspace:^';

/** The fields of a `package.json` that name what a package needs when it runs. */
const NEEDS = ['dependencies', 'peerDependencies', 'optionalDependencies'];

/** Every match of `pattern` in `text`. */
function matches(text: string, pattern: RegExp): RegExpExecArray[] {
    return [...text.matchAll(pattern)];
}

/** The crate each constant of the table names, by the constant: `PORT` is `port`. */
function constants(text: string): Map<string, string> {
    return new Map(
        matches(text, /^(?:pub )?const ([A-Z_]+): &str = "lunarlight-([a-z0-9-]+)";$/gm).map(
            ([, name = '', crate = '']) => [name, crate],
        ),
    );
}

/**
 * The component each runtime adapter carries out, by the adapter: the rows of the table that place a
 * crate as an adapter of another.
 */
export function adapters(text: string): Map<string, string> {
    return new Map(
        matches(
            text,
            /(?:Row::new|\badapter)\(\s*"lunarlight-([a-z0-9-]+)",\s*Layer::\w+,\s*(?:Role::Adapter \{\s*of: )?"lunarlight-([a-z0-9-]+)"/g,
        ).map(([, adapter = '', component = '']) => [adapter, component]),
    );
}

/**
 * The layer of each component, as a number that is lower for a lower layer: the order of the
 * variants of `Layer`, and the row that places the component's crate. An adapter is in the layer of
 * the component it carries out.
 */
export function layers(text: string): Map<string, number> {
    const body = /^pub enum Layer \{(.*?)^\}/ms.exec(text)?.[1] ?? '';
    const order = matches(body, /^ {4}(\w+),$/gm).map(([, variant]) => variant);
    const named = constants(text);
    const placed = new Map<string, number>();
    for (const [, crate, constant = '', layer = ''] of matches(
        text,
        /\b(?:core|ambient)\(\s*(?:"lunarlight-([a-z0-9-]+)"|([A-Z_]+))\s*,\s*Layer::(\w+)/g,
    )) {
        const name = crate ?? named.get(constant);
        if (name !== undefined) {
            placed.set(name, order.indexOf(layer));
        }
    }
    for (const [adapter, component] of adapters(text)) {
        placed.set(adapter, placed.get(component) ?? Number.MAX_SAFE_INTEGER);
    }
    return placed;
}

const table = `${source(LAYERS)}\n${source(ROWS)}`;
const placed = layers(table);
const adapted = adapters(table);

/** Why the package of `component` may not need `needed` at `version`, or nothing where it may. */
export function refusal(component: string, needed: string, version: unknown): string | undefined {
    const name = /^@nightworksio\/lunarlight-([a-z]+(?:-[a-z]+)*)$/.exec(needed)?.[1];
    if (name === undefined) {
        return 'a package needs nothing from outside Lunarlight when it runs';
    }
    const moves =
        version === WORKSPACE ? undefined : 'a component moves with the one that needs it';
    if (adapted.get(component) === name) {
        return moves;
    }
    const layer = (of: string) =>
        BELOW_EVERY_LAYER.includes(of) ? -1 : (placed.get(of) ?? Number.MAX_SAFE_INTEGER);
    if (
        layer(name) >= (BELOW_EVERY_LAYER.includes(component) ? -1 : (placed.get(component) ?? 0))
    ) {
        return `${name} is not in a layer below ${component}`;
    }
    return moves;
}

/** The `package.json` of the package of `component`. */
function manifest(component: string): Record<string, unknown> {
    return JSON.parse(readFileSync(join(here, component, 'package.json'), 'utf8')) as Record<
        string,
        unknown
    >;
}

test('the table is read with every component in its layer, lowest first', () => {
    expect(placed.get('secret')).toBe(0);
    expect(placed.get('port')).toBe(0);
    expect(placed.get('http')).toBe(1);
    expect(placed.get('problem')).toBe(1);
    expect(placed.get('redact')).toBe(2);
    expect(placed.get('activitypub')).toBe(3);
    expect(placed.get('cassette')).toBe(4);
    expect(placed.get('testkit')).toBe(4);
    expect(placed.get('crypto-rustcrypto')).toBe(1);
    expect(placed.get('store-fastly-kv')).toBe(3);
    expect(adapted.get('crypto-rustcrypto')).toBe('crypto');
    expect(adapted.get('store-d1')).toBe('store');
    expect(adapted.get('egress-reqwest')).toBe('egress');
    for (const component of components.filter((each) => !BELOW_EVERY_LAYER.includes(each))) {
        expect(placed.has(component), `${component} has a row`).toBe(true);
    }
});

test('a table without a row for a component places it above every layer', () => {
    const text =
        'pub enum Layer {\n    Low,\n    High,\n}\nconst A: &str = "lunarlight-a";\n' +
        'core(A, Layer::High)\ncore("lunarlight-b", Layer::Low)\n' +
        'adapter("lunarlight-c", Layer::High, "lunarlight-gone")\n' +
        'core(UNKNOWN, Layer::Low)\n';
    expect([...layers(text)]).toEqual([
        ['a', 1],
        ['b', 0],
        ['c', Number.MAX_SAFE_INTEGER],
    ]);
    expect([...layers('')]).toEqual([]);
});

test.each(components)('the package of %s needs only the components below it', (component) => {
    const described = manifest(component);
    expect(described['name']).toBe(`@nightworksio/lunarlight-${component}`);
    expect(described, 'the tools are in packages/ts/package.json').not.toHaveProperty(
        'devDependencies',
    );
    for (const field of NEEDS) {
        const needs = (described[field] ?? {}) as Record<string, unknown>;
        for (const [needed, version] of Object.entries(needs)) {
            expect(refusal(component, needed, version), `${field}: ${needed}`).toBeUndefined();
        }
    }
});

const requirements: readonly [string, string, string, unknown, string | undefined][] = [
    [
        'a component in a lower layer',
        'cassette',
        '@nightworksio/lunarlight-redact',
        WORKSPACE,
        undefined,
    ],
    [
        'a component in the lowest layer',
        'problem',
        '@nightworksio/lunarlight-secret',
        WORKSPACE,
        undefined,
    ],
    ['what the packages share', 'secret', '@nightworksio/lunarlight-bytes', WORKSPACE, undefined],
    [
        'how a package hands its work over',
        'redact',
        '@nightworksio/lunarlight-handoff',
        WORKSPACE,
        undefined,
    ],
    [
        'another version of that',
        'secret',
        '@nightworksio/lunarlight-bytes',
        '^0.1.0',
        'a component moves with the one that needs it',
    ],
    [
        'what the packages share needs none of them',
        'bytes',
        '@nightworksio/lunarlight-secret',
        WORKSPACE,
        'secret is not in a layer below bytes',
    ],
    [
        'nor one another',
        'bytes',
        '@nightworksio/lunarlight-handoff',
        WORKSPACE,
        'handoff is not in a layer below bytes',
    ],
    [
        'nor itself',
        'handoff',
        '@nightworksio/lunarlight-handoff',
        WORKSPACE,
        'handoff is not in a layer below handoff',
    ],
    [
        'another version of a component',
        'cassette',
        '@nightworksio/lunarlight-problem',
        'workspace:*',
        'a component moves with the one that needs it',
    ],
    [
        'a component in its own layer',
        'cassette',
        '@nightworksio/lunarlight-doctor',
        WORKSPACE,
        'doctor is not in a layer below cassette',
    ],
    [
        'a component in a higher layer',
        'redact',
        '@nightworksio/lunarlight-cassette',
        WORKSPACE,
        'cassette is not in a layer below redact',
    ],
    [
        'the component an adapter carries out',
        'crypto-rustcrypto',
        '@nightworksio/lunarlight-crypto',
        WORKSPACE,
        undefined,
    ],
    [
        'an adapter of a component in a lower layer',
        'webhook',
        '@nightworksio/lunarlight-crypto-rustcrypto',
        WORKSPACE,
        undefined,
    ],
    [
        'an adapter of a component in its own layer',
        'crypto',
        '@nightworksio/lunarlight-crypto-rustcrypto',
        WORKSPACE,
        'crypto-rustcrypto is not in a layer below crypto',
    ],
    [
        'another version of the component an adapter carries out',
        'crypto-rustcrypto',
        '@nightworksio/lunarlight-crypto',
        '^0.1.0',
        'a component moves with the one that needs it',
    ],
    [
        'what no layer places',
        'cassette',
        '@nightworksio/lunarlight-tools',
        WORKSPACE,
        'tools is not in a layer below cassette',
    ],
    [
        'the module, which the caller hands over',
        'redact',
        '@nightworksio/lunarlight-wasm',
        WORKSPACE,
        'wasm is not in a layer below redact',
    ],
    [
        'a library',
        'json',
        'yaml',
        '^2.0.0',
        'a package needs nothing from outside Lunarlight when it runs',
    ],
    [
        'a library of the same scope',
        'json',
        '@nightworksio/other',
        WORKSPACE,
        'a package needs nothing from outside Lunarlight when it runs',
    ],
    [
        'a name that only starts as a component',
        'json',
        '@nightworksio/lunarlight-Bytes',
        WORKSPACE,
        'a package needs nothing from outside Lunarlight when it runs',
    ],
];

// The rule refuses what it should, so that a package passing it is a package that keeps it.
test.each(requirements)(
    '%s is judged as it should be',
    (_, component, needed, version, refused) => {
        expect(refusal(component, needed, version)).toBe(refused);
    },
);
