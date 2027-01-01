// What is written in two languages is the same in both: the Rust crate's tables say what it is.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    BATCH_JSON,
    BYTES,
    DEPTH,
    EVENTS,
    EVENT_JSON,
    EXTENSIONS,
    HEADER_PREFIX,
    KINDS,
    Limits,
    MODES,
    MOST_NAME_BYTES,
    says,
    SPEC_VERSION,
} from '../src/index.ts';

test("the constants are the crate's", () => {
    expect({
        BATCH_JSON,
        EVENT_JSON,
        HEADER_PREFIX,
        KINDS: KINDS.map((kind) => [kind, says(kind)]),
        LIMITS: {
            bytes: BYTES,
            depth: DEPTH,
            events: EVENTS,
            extensions: EXTENSIONS,
        },
        MODES,
        MOST_NAME_BYTES,
        SPEC_VERSION,
    }).toEqual(tables('cloudevents'));
});

test('each limit is set by its name, and is a count', () => {
    const of = (limits: Limits): number[] => [
        limits.mostBytes(),
        limits.mostDepth(),
        limits.mostExtensions(),
        limits.mostEvents(),
    ];
    expect(of(new Limits())).toEqual([BYTES, DEPTH, EXTENSIONS, EVENTS]);
    expect(of(new Limits(1, 2, 3, 4))).toEqual([1, 2, 3, 4]);
    const limits = new Limits(1, 2, 3, 4);
    expect(of(limits.bytes(9))).toEqual([9, 2, 3, 4]);
    expect(of(limits.depth(9))).toEqual([1, 9, 3, 4]);
    expect(of(limits.extensions(9))).toEqual([1, 2, 9, 4]);
    expect(of(limits.events(9))).toEqual([1, 2, 3, 9]);
    for (const set of ['bytes', 'depth', 'extensions', 'events'] as const) {
        expect(() => limits[set](-1)).toThrow(RangeError);
    }
});
