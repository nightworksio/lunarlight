// The vectors of `vectors/idna/`: a host's name held to the grammar `lunarlight-idna` holds one to,
// which `shared`' `hostNameFault` is the one copy of in TypeScript, for this package and every other.
import { expect, test } from 'vitest';

import { hostNameFault } from '@nightworksio/lunarlight-shared';

import { vectorsOf } from '../../tools/files.ts';
import { type Fields, failures, fields, placesNamed, text } from '../../tools/vectors.ts';

/** A rule of a vector of `vectors/idna/host/`, which is `false` where it is left out. */
function rule(value: unknown): boolean {
    if (value !== undefined && typeof value !== 'boolean') {
        throw new TypeError(`${JSON.stringify(value)} is no rule`);
    }
    return value === true;
}

/** A host's name refused, by its fault and the byte it is at, as the vectors name them. */
class HostRefused extends Error {
    readonly kind: string;
    readonly at: number;

    constructor(kind: string, at: number) {
        super(`${kind} at byte ${at}`);
        this.kind = kind;
        this.at = at;
    }
}

/**
 * What `hostNameFault` answers for the `text` and the rules of a vector of `vectors/idna/host/`,
 * whose shape is written at the head of `crates/lunarlight-idna/tests/vectors.rs`: `true` where it
 * is a host name, and its fault and byte where it is none.
 */
function host(input: Fields): true {
    const given = fields(input, ['text', 'rooted', 'wildcard']);
    const fault = hostNameFault(text(given['text']), {
        rooted: rule(given['rooted']),
        wildcard: rule(given['wildcard']),
    });
    if (fault !== undefined) {
        throw new HostRefused(...fault);
    }
    return true;
}

test('every vector of a host’s name is answered as idna answers it', async () => {
    const all = vectorsOf('idna');
    expect(all.length).toBeGreaterThanOrEqual(86);
    expect(all.every(({ path }) => path.startsWith('host/'))).toBe(true);
    expect(await failures(all, host, placesNamed('at'))).toEqual([]);
});

test('a vector of a host’s name this runner does not know is refused', () => {
    expect(() => host({ text: 'a', port: 1 })).toThrow('does not know how to answer port');
    expect(() => host({ text: 'a', rooted: 'yes' })).toThrow('is no rule');
});
