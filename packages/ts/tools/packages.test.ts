// A package needs only the components placed below it (AGENTS.md, rule 1), as its `package.json`
// says.
//
// Each package's dependencies are judged against the table that places every component, as the
// architecture crate's test writes it into its `tables.json` for the packages: the layers in
// order, the layer of each component, the component each adapter carries out, and the rank of each
// within its layer. A package may need a component of a lower layer, or of its own layer at a lower
// rank, and the packages that are no component and have no crate, which every package may need, at
// the version of the workspace. An adapter is in the layer of the component it carries out, at a
// rank above it, and so it may need that component. So is a package that holds one family of a
// component's calls, which has no crate of its own and stands one rank above the component.
// Nothing from outside Lunarlight is needed when a package runs: what it is built and tested with
// is the root's.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test } from 'vitest';

import { components, tables } from './files.ts';

const here = join(import.meta.dirname, '..');

/**
 * The packages below every layer: what the packages share among themselves and promise nobody
 * else, `shared`, the reader of a structure its crate holds, `bytes`, and the byte codecs of
 * `encoding`. Each needs nothing, and any package may need it.
 */
const BELOW_EVERY_LAYER = ['bytes', 'encoding', 'handoff', 'shared'];

/**
 * The packages that each hold one family of a component's calls, by the package, with the component:
 * its crate is one, and its package is cut so that a caller takes only the calls it makes. Each is
 * placed as an adapter of its component is, in its layer and a rank above it, and needs it.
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
    /** The rank of each component and each adapter within its layer, lowest first. */
    readonly RANKS: Readonly<Record<string, number>>;
}

/** Where a component stands: its layer and its rank within it, each lower for what is lower. */
interface Place {
    readonly layer: number;
    readonly rank: number;
}

/** Below every layer, where the packages that are no component stand. */
const BELOW: Place = { layer: -1, rank: 0 };

/** The lowest place a component has, which a package of no row is judged from: it needs nothing. */
const LOWEST: Place = { layer: 0, rank: 0 };

/** Above every layer, where a name of no row stands: nothing may need it. */
const ABOVE: Place = { layer: Number.MAX_SAFE_INTEGER, rank: 0 };

/**
 * The place of each component. An adapter is in the layer of the component it carries out, at the
 * rank the table gives it, and one the table gives none stands one rank above its component.
 */
export function places(table: Table): Map<string, Place> {
    const placed = new Map<string, Place>(
        Object.entries(table.COMPONENTS).map(([name, layer]) => [
            name,
            { layer: table.LAYERS.indexOf(layer), rank: table.RANKS[name] ?? 0 },
        ]),
    );
    for (const [adapter, component] of Object.entries(table.ADAPTERS)) {
        const carried = placed.get(component) ?? ABOVE;
        placed.set(adapter, {
            layer: carried.layer,
            rank: table.RANKS[adapter] ?? carried.rank + 1,
        });
    }
    return placed;
}

/** Whether `one` stands below `other`: in a lower layer, or in its layer at a lower rank. */
export function below(one: Place, other: Place): boolean {
    return one.layer < other.layer || (one.layer === other.layer && one.rank < other.rank);
}

const read = tables('arch') as unknown as Table;
const table: Table = { ...read, ADAPTERS: { ...read.ADAPTERS, ...FAMILIES } };
const placed = places(table);
const adapted = new Map(Object.entries(table.ADAPTERS));

/** Why the package of `component` may not need `needed` at `version`, or nothing where it may. */
export function refusal(component: string, needed: string, version: unknown): string | undefined {
    const name = /^@nightworksio\/lunarlight-([a-z][a-z\d]*(?:-[a-z][a-z\d]*)*)$/.exec(needed)?.[1];
    if (name === undefined) {
        return 'a package needs nothing from outside Lunarlight when it runs';
    }
    const to = BELOW_EVERY_LAYER.includes(name) ? BELOW : (placed.get(name) ?? ABOVE);
    const from = BELOW_EVERY_LAYER.includes(component) ? BELOW : (placed.get(component) ?? LOWEST);
    if (!below(to, from)) {
        return `${name} is not placed below ${component}`;
    }
    return version === WORKSPACE ? undefined : 'a component moves with the one that needs it';
}

/** The `package.json` of the package of `component`. */
function manifest(component: string): Record<string, unknown> {
    return JSON.parse(readFileSync(join(here, component, 'package.json'), 'utf8')) as Record<
        string,
        unknown
    >;
}

test('the table is read with every component in its layer and at its rank', () => {
    expect(placed.get('port')).toEqual({ layer: 0, rank: 0 });
    expect(placed.get('clock')).toEqual({ layer: 0, rank: 1 });
    expect(placed.get('secret')).toEqual({ layer: 0, rank: 2 });
    expect(placed.get('problem')).toEqual({ layer: 1, rank: 0 });
    expect(placed.get('http')).toEqual({ layer: 1, rank: 1 });
    expect(placed.get('slack')).toEqual({ layer: 2, rank: 0 });
    expect(placed.get('redact')).toEqual({ layer: 2, rank: 0 });
    expect(placed.get('activitypub')).toEqual({ layer: 2, rank: 1 });
    expect(placed.get('chat')).toEqual({ layer: 2, rank: 2 });
    expect(placed.get('cassette')).toEqual({ layer: 4, rank: 0 });
    expect(placed.get('testkit')).toEqual({ layer: 4, rank: 0 });
    expect(placed.get('crypto')).toEqual({ layer: 1, rank: 2 });
    expect(placed.get('crypto-rustcrypto')).toEqual({ layer: 1, rank: 3 });
    expect(placed.get('store-fastly-kv')).toEqual({ layer: 3, rank: 1 });
    expect(placed.get('store-js')).toEqual({ layer: 3, rank: 2 });
    expect(placed.get('store-d1')).toEqual({ layer: 3, rank: 3 });
    expect(placed.get('forge')).toEqual({ layer: 2, rank: 0 });
    expect(placed.get('forge-pulls')).toEqual({ layer: 2, rank: 1 });
    expect(adapted.get('crypto-rustcrypto')).toBe('crypto');
    expect(adapted.get('store-d1')).toBe('store');
    expect(adapted.get('egress-reqwest')).toBe('egress');
    for (const component of components.filter((each) => !BELOW_EVERY_LAYER.includes(each))) {
        expect(placed.has(component), `${component} has a row`).toBe(true);
    }
});

test('a component is placed by its layer and its rank, and an adapter by its component', () => {
    const table = {
        LAYERS: ['Low', 'High'],
        COMPONENTS: { a: 'High', b: 'Low' },
        ADAPTERS: { c: 'gone', d: 'a', e: 'a', f: 'b' },
        RANKS: { a: 2, d: 5, f: 0 },
    };
    expect([...places(table)]).toEqual([
        // The rank the table gives it.
        ['a', { layer: 1, rank: 2 }],
        // The lowest rank where the table gives none.
        ['b', { layer: 0, rank: 0 }],
        // An adapter of a component without a row is above every layer.
        ['c', { layer: Number.MAX_SAFE_INTEGER, rank: 1 }],
        // An adapter is in its component's layer at the rank the table gives it,
        ['d', { layer: 1, rank: 5 }],
        // and one rank above its component where the table gives it none,
        ['e', { layer: 1, rank: 3 }],
        // which a rank of 0 is not.
        ['f', { layer: 0, rank: 0 }],
    ]);
    expect([...places({ LAYERS: [], COMPONENTS: {}, ADAPTERS: {}, RANKS: {} })]).toEqual([]);
});

const order: readonly [string, Place, Place, boolean][] = [
    ['a lower layer at the same rank', { layer: 1, rank: 1 }, { layer: 2, rank: 1 }, true],
    ['a lower layer at a higher rank', { layer: 1, rank: 3 }, { layer: 2, rank: 0 }, true],
    ['a lower layer at a lower rank', { layer: 1, rank: 0 }, { layer: 2, rank: 3 }, true],
    ['its own layer at a lower rank', { layer: 2, rank: 0 }, { layer: 2, rank: 1 }, true],
    ['its own layer at the same rank', { layer: 2, rank: 1 }, { layer: 2, rank: 1 }, false],
    ['its own layer at a higher rank', { layer: 2, rank: 2 }, { layer: 2, rank: 1 }, false],
    ['a higher layer at a lower rank', { layer: 3, rank: 0 }, { layer: 2, rank: 1 }, false],
    ['a higher layer at the same rank', { layer: 3, rank: 1 }, { layer: 2, rank: 1 }, false],
    ['a higher layer at a higher rank', { layer: 3, rank: 2 }, { layer: 2, rank: 1 }, false],
];

// A layer comes before a rank: a rank orders the components of one layer alone.
test.each(order)('%s is below or it is not', (_, one, other, lower) => {
    expect(below(one, other)).toBe(lower);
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

// npm warns whoever installs a package on an older Node than it names, and the Node every package
// promises is the one the gate runs on.
test.each(components)('the package of %s names the Node it is tested on', (component) => {
    expect(manifest(component)['engines']).toEqual(manifest('.')['engines']);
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
        'a component of its own layer at a lower rank',
        'units',
        '@nightworksio/lunarlight-named',
        WORKSPACE,
        undefined,
    ],
    [
        'a component of its own layer at a higher rank',
        'named',
        '@nightworksio/lunarlight-units',
        WORKSPACE,
        'units is not placed below named',
    ],
    [
        'a component of its own layer at its own rank, above the lowest',
        'rand',
        '@nightworksio/lunarlight-secret',
        WORKSPACE,
        'secret is not placed below rand',
    ],
    [
        'a component of a lower layer at a higher rank',
        'redact',
        '@nightworksio/lunarlight-codegen',
        WORKSPACE,
        undefined,
    ],
    [
        'a component of a higher layer at a lower rank',
        'chat',
        '@nightworksio/lunarlight-egress',
        WORKSPACE,
        'egress is not placed below chat',
    ],
    [
        'another version of a component of its own layer at a lower rank',
        'units',
        '@nightworksio/lunarlight-named',
        '^0.1.0',
        'a component moves with the one that needs it',
    ],
    ['what the packages share', 'secret', '@nightworksio/lunarlight-shared', WORKSPACE, undefined],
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
        '@nightworksio/lunarlight-shared',
        '^0.1.0',
        'a component moves with the one that needs it',
    ],
    [
        'what the packages share needs none of them',
        'shared',
        '@nightworksio/lunarlight-secret',
        WORKSPACE,
        'secret is not placed below shared',
    ],
    [
        'nor one another',
        'shared',
        '@nightworksio/lunarlight-handoff',
        WORKSPACE,
        'handoff is not placed below shared',
    ],
    [
        'nor itself',
        'handoff',
        '@nightworksio/lunarlight-handoff',
        WORKSPACE,
        'handoff is not placed below handoff',
    ],
    [
        'another version of a component',
        'cassette',
        '@nightworksio/lunarlight-problem',
        'workspace:*',
        'a component moves with the one that needs it',
    ],
    [
        'a component of its own layer at its own rank',
        'cassette',
        '@nightworksio/lunarlight-doctor',
        WORKSPACE,
        'doctor is not placed below cassette',
    ],
    [
        'a component in a higher layer',
        'redact',
        '@nightworksio/lunarlight-cassette',
        WORKSPACE,
        'cassette is not placed below redact',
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
        'crypto-rustcrypto is not placed below crypto',
    ],
    [
        'the glue an adapter shares, a rank below it',
        'store-d1',
        '@nightworksio/lunarlight-store-js',
        WORKSPACE,
        undefined,
    ],
    [
        'an adapter the glue is shared by, a rank above it',
        'store-js',
        '@nightworksio/lunarlight-store-d1',
        WORKSPACE,
        'store-d1 is not placed below store-js',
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
        'a family of the calls of a component, from that component',
        'forge',
        '@nightworksio/lunarlight-forge-pulls',
        WORKSPACE,
        'forge-pulls is not placed below forge',
    ],
    [
        'another family of the calls of its component',
        'forge-pulls',
        '@nightworksio/lunarlight-forge-ci',
        WORKSPACE,
        'forge-ci is not placed below forge-pulls',
    ],
    [
        'a family of the calls of a component at its own rank',
        'gateway',
        '@nightworksio/lunarlight-forge-pulls',
        WORKSPACE,
        'forge-pulls is not placed below gateway',
    ],
    [
        'a family of the calls of a component at a lower rank',
        'chat',
        '@nightworksio/lunarlight-forge-pulls',
        WORKSPACE,
        undefined,
    ],
    [
        'anything, for a package of no row',
        'tools',
        '@nightworksio/lunarlight-port',
        WORKSPACE,
        'port is not placed below tools',
    ],
    [
        'what the packages share, for a package of no row',
        'tools',
        '@nightworksio/lunarlight-shared',
        WORKSPACE,
        undefined,
    ],
    [
        'what no layer places',
        'cassette',
        '@nightworksio/lunarlight-tools',
        WORKSPACE,
        'tools is not placed below cassette',
    ],
    [
        'the module, which the caller hands over',
        'redact',
        '@nightworksio/lunarlight-wasm',
        WORKSPACE,
        'wasm is not placed below redact',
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
        'a name whose part starts with a digit',
        'json',
        '@nightworksio/lunarlight-store-1d',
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
