// Every bound and every kind is the Rust crate's, as the crate's own test writes them into its
// tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    ABSOLUTE,
    ID_BYTES,
    IDLE,
    KEY_PREFIX,
    KINDS,
    SAFE_METHODS,
    TOUCH,
    refused,
    says,
} from '../src/index.ts';

test('every bound and every kind is the Rust crate’s', () => {
    expect({
        ABSOLUTE,
        ID_BYTES,
        IDLE,
        KEY_PREFIX,
        KINDS: KINDS.map((kind) => [kind, says(kind), refused(kind)]),
        SAFE_METHODS,
        TOUCH,
    }).toEqual(tables('session'));
});
