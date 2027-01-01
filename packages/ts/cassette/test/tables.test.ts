// Every list of words and every limit is the Rust crate's, as the crate's own test writes them into
// its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { FAILURES } from '../src/cassette.ts';
import { HEADERS, TELLING } from '../src/credentials.ts';
import { Limits, ReadError, Refused, Strayed, VERSION, type Wanted } from '../src/index.ts';
import { NAMED, NAMING } from '../src/json.ts';
import { Place } from '../src/leak.ts';
import { MOST_MARKER_CHARS } from '../src/marker.ts';
import {
    COMPRESSED_MAGIC,
    COMPRESSED_TYPES,
    KEPT,
    MOST_BODY_BYTES,
    SHORTEST_FROM_URL,
} from '../src/scrub.ts';

test('every list of words and every limit is the Rust crate’s', () => {
    expect({
        COMPRESSED_MAGIC,
        COMPRESSED_TYPES,
        FAILURES,
        HEADERS: [...HEADERS],
        KEPT,
        LIMITS: { bytes: new Limits().mostBytes() },
        MOST_MARKER_CHARS,
        MOST_BODY_BYTES,
        NAMED,
        NAMING,
        SHORTEST_FROM_URL,
        TELLING,
        VERSION,
    }).toEqual(
        Object.fromEntries(
            Object.entries(tables('cassette')).filter(([name]) => name !== 'WANTED'),
        ),
    );
});

test('what a part of a cassette has to be has the Rust crate’s names and words', () => {
    const named = tables('cassette')['WANTED'] as [Wanted, string][];
    expect(named.length).toBeGreaterThan(15);
    for (const [name, words] of named) {
        const error = ReadError.invalid('exchanges', name);
        expect(error.wanted).toBe(name);
        expect(error.message).toBe(`exchanges in the cassette is not ${words}`);
    }
});

test('an error carries the id and the arguments of what it says', () => {
    expect(
        JSON.stringify(ReadError.invalid('exchanges[0].failure', 'failure', 'broken').said),
    ).toBe(
        '{"id":"cassette.read.meant","arguments":{"what":{"id":"cassette.read.invalid","arguments":{"place":"exchanges[0].failure","wanted":{"id":"cassette.wanted.failure","arguments":{}}}},"meant":"broken"}}',
    );
    // Where a credential is names headers of the recording, and a line of a replay a request, so
    // neither leaves as JSON.
    expect(JSON.stringify(Refused.leak([Place.url(0)]).said)).toBe(
        '{"id":"cassette.refused.leak","arguments":{"places":null}}',
    );
    expect(JSON.stringify(new Strayed(['GET https://api.example/'], []).said)).toBe(
        '{"id":"cassette.strayed.differs","arguments":{"lines":null}}',
    );
});
