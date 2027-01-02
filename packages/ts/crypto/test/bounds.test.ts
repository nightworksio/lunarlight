// The bounds an authority's network and its path length are held to, each side of each.
import { expect, test } from 'vitest';

import { x509 } from '../src/index.ts';

const { MadeError, Network, SelfSignedAuthority } = x509;

test('a network of fewer bits than none is none, whatever its address', () => {
    const nowhere = new Uint8Array(4);
    expect(Network.of(nowhere, 0)).toBeInstanceOf(Network);
    expect(() => Network.of(nowhere, -1)).toThrow(new MadeError('network'));
    expect(() => Network.of(nowhere, 33)).toThrow(new MadeError('network'));
});

test('a path length that is none is refused with the lengths there are', () => {
    const refused = new RangeError('a path length is a whole number from 0 to 4294967295');
    for (const longest of [-1, 0.5, 2 ** 32]) {
        expect(() => SelfSignedAuthority.ofAnyName('CA').withPathLength(longest)).toThrow(refused);
    }
});
