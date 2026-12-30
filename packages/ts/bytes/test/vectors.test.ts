// The vectors of `vectors/bytes/`: a structure's bytes read in turn with `ByteReader`, whether a
// text is hexadecimal in lower case, and a text's digits read within a bound.
import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';

test('every vector is answered', async () => {
    const all = vectorsOf('bytes');
    expect(all.length).toBeGreaterThanOrEqual(38);
    expect(await failures(all, answer)).toEqual([]);
});

test('a read this runner does not know is refused', () => {
    expect(() => answer({ hex: '00', reads: ['u8'] })).toThrow('no read named u8');
    expect(() => answer({ hex: '00', reads: [{ take: 1, more: 1 }] })).toThrow(
        'does not know how to answer more',
    );
});
