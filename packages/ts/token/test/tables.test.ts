// Every bound of the form and every kind is the Rust crate's, as the crate's own test writes them
// into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    CODE_LABEL,
    DIGITS,
    DRAWN_BYTES,
    ED25519_BYTES,
    FEWEST_DIGITS,
    KEPT_PREFIX,
    MOST_DIGITS,
    MOST_DRAWS,
    FEWEST_KEY_BYTES,
    HASH_PREFIX,
    HMAC_BYTES,
    KINDS,
    LABEL,
    LEEWAY,
    MOST_LIFE,
    MOST_NAME_BYTES,
    MOST_SECOND,
    MOST_SUBJECT_BYTES,
    MOST_TOKEN_BYTES,
    NONCE_BYTES,
    RANDOM_BYTES,
    TOKEN_VERSION,
    VERSION_PREFIX,
    refused,
    says,
} from '../src/index.ts';

test('every bound and every kind is the Rust crate’s', () => {
    expect({
        CODE_LABEL,
        DIGITS,
        DRAWN_BYTES,
        ED25519_BYTES,
        FEWEST_DIGITS,
        KEPT_PREFIX,
        MOST_DIGITS,
        MOST_DRAWS,
        FEWEST_KEY_BYTES,
        HASH_PREFIX,
        HMAC_BYTES,
        KINDS: KINDS.map((kind) => [kind, says(kind), refused(kind)]),
        LABEL,
        LEEWAY,
        MOST_LIFE,
        MOST_NAME_BYTES,
        MOST_SECOND,
        MOST_SUBJECT_BYTES,
        MOST_TOKEN_BYTES,
        NONCE_BYTES,
        RANDOM_BYTES,
        VERSION: TOKEN_VERSION,
        VERSION_PREFIX,
    }).toEqual(tables('token'));
});
