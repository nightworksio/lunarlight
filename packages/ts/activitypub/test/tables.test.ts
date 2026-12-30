// The limits a caller is given where it sets none, and each fixed bound, are the Rust crate's, as
// the crate's own test writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { BYTES, DEPTH, Limits, MOST_COUNT, MOST_DIGEST } from '../src/index.ts';
import { NAME } from '../src/inbox.ts';
import { LABEL, MOST_ANSWER_BYTES } from '../src/outbox.ts';
import { MOST_RESOURCE } from '../src/webfinger.ts';

test('the default limits are the Rust crate’s', () => {
    const limits = new Limits();
    expect(tables('activitypub')['LIMITS']).toEqual({
        bytes: limits.mostBytes(),
        depth: limits.mostDepth(),
    });
    expect(tables('activitypub')['LIMITS']).toEqual({ bytes: BYTES, depth: DEPTH });
});

test('each fixed bound, what a name begins with, and the label a signature travels under, is the Rust crate’s', () => {
    expect({
        LIMITS: { bytes: BYTES, depth: DEPTH },
        LABEL,
        MOST_ANSWER_BYTES,
        MOST_COUNT,
        MOST_DIGEST,
        MOST_RESOURCE,
        NAME,
    }).toEqual(tables('activitypub'));
});
