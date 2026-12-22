import { describe, expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { MOST_CODE, MOST_DEPTH } from '../src/answer.ts';
import {
    DRAWN_BYTES,
    INTERVAL,
    LONGEST,
    MARGIN,
    MOST_ANSWER_BYTES,
    MOST_CALLBACK_BYTES,
    MOST_CALLBACK_FIELDS,
    MOST_STATE_CHARS,
    MOST_VERIFIER_CHARS,
    SHORTEST,
    SLOWER,
} from '../src/index.ts';

describe('the bounds and the waits', () => {
    test("are the Rust crate's, in bytes, characters and whole seconds", () => {
        expect({
            DRAWN_BYTES,
            HELD_LONGEST: LONGEST,
            HELD_MARGIN: MARGIN,
            INTERVAL,
            MOST_ANSWER_BYTES,
            MOST_ANSWER_DEPTH: MOST_DEPTH,
            MOST_CALLBACK_BYTES,
            MOST_CALLBACK_FIELDS,
            MOST_CODE,
            MOST_STATE_CHARS,
            MOST_VERIFIER_CHARS,
            SHORTEST,
            SLOWER,
        }).toEqual(tables('oauth'));
    });
});
