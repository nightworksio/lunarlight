// The limits a caller is given where it sets none are the Rust crate's, as the crate's own test
// writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { Limits, ML_DSA_44_LENGTH, ML_DSA_65_LENGTH, ML_DSA_87_LENGTH, der } from '../src/index.ts';

test('the default limits are the Rust crate’s', () => {
    const limits = new Limits();
    expect(tables('crypto')['JWK_LIMITS']).toEqual({
        bytes: limits.mostBytes(),
        keys: limits.mostKeys(),
    });
});

test('an ML-DSA key is as long, and a tag number as large, as the Rust crate reads them', () => {
    expect(tables('crypto')['ML_DSA_LENGTHS']).toEqual({
        ml_dsa_44: ML_DSA_44_LENGTH,
        ml_dsa_65: ML_DSA_65_LENGTH,
        ml_dsa_87: ML_DSA_87_LENGTH,
    });
    expect(tables('crypto')['MOST_TAG_NUMBER']).toBe(der.MOST_TAG_NUMBER);
});
