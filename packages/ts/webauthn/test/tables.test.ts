// Every bound is the Rust crate's, as the crate's own test writes them into its tables, so the two
// cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    ALGORITHMS,
    CHALLENGE_LENGTH,
    FEWEST_CHALLENGE_BYTES,
    FEWEST_LIFETIME,
    LIFETIME,
    MOST_APP_ID_BYTES,
    MOST_CEREMONY_BYTES,
    MOST_CHALLENGE_BYTES,
    MOST_CLIENT_DATA_BYTES,
    MOST_CONFIGURATION_BYTES,
    MOST_EXTENSION_BYTES,
    MOST_ID_BYTES,
    MOST_LIFETIME,
    MOST_LISTED,
    MOST_METADATA_BYTES,
    MOST_MODEL_KEYS,
    MOST_MODEL_ROOTS,
    MOST_MODELS,
    MOST_NAME_BYTES,
    MOST_RECORD_BYTES,
    MOST_RESPONSE_BYTES,
    MOST_SKEW,
    MOST_STATEMENTS,
    MOST_TRANSPORT_CHARS,
    MOST_TRANSPORTS,
    MOST_USER_BYTES,
} from '../src/index.ts';

test('every bound is the Rust crate’s', () => {
    expect({
        ALGORITHMS,
        CHALLENGE_LENGTH,
        FEWEST_CHALLENGE_BYTES,
        FEWEST_LIFETIME,
        LIFETIME,
        MOST_APP_ID_BYTES,
        MOST_CEREMONY_BYTES,
        MOST_CHALLENGE_BYTES,
        MOST_CLIENT_DATA_BYTES,
        MOST_CONFIGURATION_BYTES,
        MOST_EXTENSION_BYTES,
        MOST_ID_BYTES,
        MOST_LIFETIME,
        MOST_LISTED,
        MOST_METADATA_BYTES,
        MOST_MODEL_KEYS,
        MOST_MODEL_ROOTS,
        MOST_MODELS,
        MOST_NAME_BYTES,
        MOST_RECORD_BYTES,
        MOST_RESPONSE_BYTES,
        MOST_SKEW,
        MOST_STATEMENTS,
        MOST_TRANSPORT_CHARS,
        MOST_TRANSPORTS,
        MOST_USER_BYTES,
    }).toEqual(tables('webauthn'));
});
