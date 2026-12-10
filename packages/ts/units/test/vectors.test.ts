import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of write/, read/, duration/ and rate/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(207);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'read', text: '1 kB', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'read', text: '1 kB', bare: 'octal' })).toThrow(
        'octal is no meaning of a bare letter',
    );
    for (const asked of [
        { bytes: '1', system: 'octal' },
        { bytes: '1', system: 'decimal', places: 4 },
    ]) {
        expect(() => answer({ kind: 'write', ...asked })).toThrow('asks for no size this writes');
    }
    expect(() => answer({ kind: 'write', bytes: '1', system: 'decimal', places: '1' })).toThrow(
        '"1" is no number',
    );
});
