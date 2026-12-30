import { Limits } from '@nightworksio/lunarlight-crypto';
import { describe, expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { MOST_CODE, MOST_DEPTH } from '../src/answer.ts';
import {
    AccessTokens,
    DRAWN_BYTES,
    INTERVAL,
    Introspector,
    LONGEST,
    MARGIN,
    MOST_ANSWER_BYTES,
    MOST_CALLBACK_BYTES,
    MOST_CALLBACK_FIELDS,
    MOST_STATE_CHARS,
    MOST_VERIFIER_CHARS,
    ProviderKeys,
    ProviderMetadata,
    SHORTEST,
    SLOWER,
} from '../src/index.ts';
import { IN_AN_ID_TOKEN, OF_AN_ID_TOKEN } from '../src/token-form.ts';

describe('the bounds, the waits and the claims', () => {
    test("are the Rust crate's, in bytes, characters and whole seconds", () => {
        expect({
            ACCESS_LEEWAY: AccessTokens.LEEWAY,
            DRAWN_BYTES,
            HELD_LONGEST: LONGEST,
            HELD_MARGIN: MARGIN,
            IN_AN_ID_TOKEN,
            INTERVAL,
            INTROSPECTED_KEEP: Introspector.KEEP,
            INTROSPECTED_LEEWAY: Introspector.LEEWAY,
            INTROSPECTED_LONGEST: Introspector.LONGEST,
            INTROSPECTED_MOST_KEPT: Introspector.MOST_KEPT,
            INTROSPECTED_MOST_REFUSED: Introspector.MOST_REFUSED,
            INTROSPECTED_REFUSED: Introspector.REFUSED,
            KEYS_BETWEEN: ProviderKeys.BETWEEN,
            KEYS_LAST: ProviderKeys.LAST,
            KEYS_LEAST: ProviderKeys.LEAST,
            KEYS_MOST: ProviderKeys.MOST,
            KEYS_MOST_BYTES: new Limits().mostBytes(),
            KEYS_MOST_KEYS: new Limits().mostKeys(),
            METADATA_BETWEEN: ProviderMetadata.BETWEEN,
            METADATA_LAST: ProviderMetadata.LAST,
            METADATA_LEAST: ProviderMetadata.LEAST,
            METADATA_MOST: ProviderMetadata.MOST,
            MOST_ANSWER_BYTES,
            MOST_ANSWER_DEPTH: MOST_DEPTH,
            MOST_CALLBACK_BYTES,
            MOST_CALLBACK_FIELDS,
            MOST_CODE,
            MOST_STATE_CHARS,
            MOST_VERIFIER_CHARS,
            OF_AN_ID_TOKEN,
            SHORTEST,
            SLOWER,
        }).toEqual(tables('oauth'));
    });
});
