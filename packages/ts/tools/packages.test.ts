// A package needs only the components below it (AGENTS.md, rule 1), as its `package.json` says.
//
// Each package's dependencies are judged against the table that places every component in its
// layer, as the architecture crate's test writes it into its `tables.json` for the packages: the
// layers in order, the layer of each component, the component each adapter carries out, and the
// components of its own layer each component may need. A package may need a component in a lower
// layer or one of those, and the packages that are no component and have no crate, which every
// package may need, at the version of the workspace. An adapter is in the layer of the component it
// carries out, and needs that component, and so does a package that holds one family of a
// component's calls, which has no crate of its own either. Nothing from outside Lunarlight is
// needed when a package runs: what it is built and tested with is the root's.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test } from 'vitest';

import { components, tables } from './files.ts';

const here = join(import.meta.dirname, '..');

/**
 * The packages below every layer, each with how far below: what the packages share among
 * themselves, `bytes` beside the reader of a structure its crate holds, and under them `encoding`,
 * whose hexadecimal `bytes` writes a UUID in. Any package may need one of them; `encoding` needs
 * nothing, and the two above it nothing but `encoding`, not one another.
 */
const BELOW_EVERY_LAYER: ReadonlyMap<string, number> = new Map([
    ['encoding', -2],
    ['bytes', -1],
    ['handoff', -1],
]);

/**
 * The packages that each hold one family of a component's calls, by the package, with the component:
 * its crate is one, and its package is cut so that a caller takes only the calls it makes. Each is
 * placed as an adapter of its component is, in its layer, and needs it.
 */
const FAMILIES: Readonly<Record<string, string>> = {
    'forge-admin': 'forge',
    'forge-ci': 'forge',
    'forge-contents': 'forge',
    'forge-events': 'forge',
    'forge-graphql': 'forge',
    'forge-pulls': 'forge',
};

/** The version every package of the workspace is needed at. */
const WORKSPACE = 'workspace:^';

/** The fields of a `package.json` that name what a package needs when it runs. */
const NEEDS = ['dependencies', 'peerDependencies', 'optionalDependencies'];

/** The table the architecture crate's test writes: what the layer rule of the packages reads. */
interface Table {
    /** The layers, lowest first. */
    readonly LAYERS: readonly string[];
    /** The layer of each component. */
    readonly COMPONENTS: Readonly<Record<string, string>>;
    /** The component each runtime adapter carries out, by the adapter. */
    readonly ADAPTERS: Readonly<Record<string, string>>;
    /** The components of its own layer each component may need, by the component. */
    readonly SIBLINGS: Readonly<Record<string, readonly string[]>>;
}

/**
 * The layer of each component, as a number that is lower for a lower layer. An adapter is in the
 * layer of the component it carries out.
 */
export function layers(table: Omit<Table, 'SIBLINGS'>): Map<string, number> {
    const placed = new Map<string, number>(
        Object.entries(table.COMPONENTS).map(([name, layer]) => [
            name,
            table.LAYERS.indexOf(layer),
        ]),
    );
    for (const [adapter, component] of Object.entries(table.ADAPTERS)) {
        placed.set(adapter, placed.get(component) ?? Number.MAX_SAFE_INTEGER);
    }
    return placed;
}

const read = tables('arch') as unknown as Table;
const table: Table = { ...read, ADAPTERS: { ...read.ADAPTERS, ...FAMILIES } };
const placed = layers(table);
const adapted = new Map(Object.entries(table.ADAPTERS));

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
    const layer = (of: string, unplaced: number) =>
        BELOW_EVERY_LAYER.get(of) ?? placed.get(of) ?? unplaced;
    // A component of its own layer is needed only where the table lists it beside the component.
    const sibling = table.SIBLINGS[component]?.includes(name) === true;
    if (!sibling && layer(name, Number.MAX_SAFE_INTEGER) >= layer(component, 0)) {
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
    for (const component of components.filter((each) => !BELOW_EVERY_LAYER.has(each))) {
        expect(placed.has(component), `${component} has a row`).toBe(true);
    }
});

test('an adapter of a component without a row is placed above every layer', () => {
    const table = {
        LAYERS: ['Low', 'High'],
        COMPONENTS: { a: 'High', b: 'Low' },
        ADAPTERS: { c: 'gone' },
    };
    expect([...layers(table)]).toEqual([
        ['a', 1],
        ['b', 0],
        ['c', Number.MAX_SAFE_INTEGER],
    ]);
    expect([...layers({ LAYERS: [], COMPONENTS: {}, ADAPTERS: {} })]).toEqual([]);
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
    [
        'a component of its own layer the table lists beside it',
        'units',
        '@nightworksio/lunarlight-named',
        WORKSPACE,
        undefined,
    ],
    [
        'a component of its own layer the table does not list beside it',
        'named',
        '@nightworksio/lunarlight-units',
        WORKSPACE,
        'units is not in a layer below named',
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
        'but the byte codecs, which are below it',
        'bytes',
        '@nightworksio/lunarlight-encoding',
        WORKSPACE,
        undefined,
    ],
    [
        'which every package may need',
        'http',
        '@nightworksio/lunarlight-encoding',
        WORKSPACE,
        undefined,
    ],
    [
        'and which need nothing, not what is above them',
        'encoding',
        '@nightworksio/lunarlight-bytes',
        WORKSPACE,
        'bytes is not in a layer below encoding',
    ],
    [
        'nor themselves',
        'encoding',
        '@nightworksio/lunarlight-encoding',
        WORKSPACE,
        'encoding is not in a layer below encoding',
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
        'the component a family of its calls is cut from',
        'forge-pulls',
        '@nightworksio/lunarlight-forge',
        WORKSPACE,
        undefined,
    ],
    [
        'a family of the calls of a component in its own layer',
        'gateway',
        '@nightworksio/lunarlight-forge-pulls',
        WORKSPACE,
        'forge-pulls is not in a layer below gateway',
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
