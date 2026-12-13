import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of gtin/, iban/, vat/, kvk/, postcode/, phone/, dialling/, eleven/ and mod97/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(410);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess', text: '1' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'kvk', text: '12345678', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'phone', text: '0612345678', plan: { code: 0 } })).toThrow(
        'is no plan',
    );
});
