import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of gtin/, iban/, vat/, kvk/, postcode/, phone/, dialling/, eleven/, mod97/ and date/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(472);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess', text: '1' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'kvk', text: '12345678', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    // A field of another kind is refused, where it would be passed over.
    expect(() => answer({ kind: 'gtin', text: '6291041500213', country: 'NL' })).toThrow(
        'does not know how to answer country',
    );
    expect(() => answer({ kind: 'vat', text: 'NL000099998B57', plan: { code: 31 } })).toThrow(
        'does not know how to answer plan',
    );
    expect(() => answer({ kind: 'eleven', text: '123456782', from: { code: 31 } })).toThrow(
        'does not know how to answer from',
    );
    expect(() => answer({ kind: 'phone', text: '0612345678', plan: { code: 0 } })).toThrow(
        'is no plan',
    );
});
