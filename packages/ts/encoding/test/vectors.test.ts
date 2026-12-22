import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of base64/, hex/ and percent/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(206);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'base64/guess' })).toThrow('no kind of case base64/guess');
    expect(() => answer({ kind: 'percent/form', text: '', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'base64/encode', hex: '00', url: 1 })).toThrow('1 is no choice');
    expect(() => answer({ kind: 'hex/encode', base64: 'Zg' })).toThrow('"Zg" is no base64');
});
