// The revisions, the methods, the codes, the headers, the bounds and the reasons are the Rust
// crate's, as the crate's own test writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    ASSUMED,
    GREETED,
    LATEST,
    Limits,
    MOST_PLACES,
    REASONS,
    REVISIONS,
    batches,
    http,
    method,
    statusOf,
} from '../src/index.ts';

const table = tables('mcp');

test('the revisions are the Rust crate’s', () => {
    expect(table['REVISIONS']).toEqual({
        ALL: REVISIONS,
        ASSUMED,
        BATCHES: REVISIONS.filter(batches),
        GREETED,
        LATEST,
    });
});

test('the methods and the codes are the Rust crate’s', () => {
    const {
        BUSY,
        HEADER_MISMATCH,
        RESOURCE_NOT_FOUND,
        UNSUPPORTED_VERSION,
        CLIENT_CAPABILITIES,
        PROTOCOL_VERSION,
        SERVER_INFO,
        ...methods
    } = method;
    expect(table['METHODS']).toEqual(methods);
    expect(table['META']).toEqual({ CLIENT_CAPABILITIES, PROTOCOL_VERSION, SERVER_INFO });
    expect(table['CODES']).toEqual({
        BUSY,
        HEADER_MISMATCH,
        RESOURCE_NOT_FOUND,
        UNSUPPORTED_VERSION,
    });
});

test('the headers and the bound of a session id are the Rust crate’s', () => {
    expect(table['HEADERS']).toEqual({
        EVENT_STREAM: http.EVENT_STREAM,
        METHOD: http.METHOD_HEADER,
        NAME: http.NAME_HEADER,
        SESSION: http.SESSION_HEADER,
        VERSION: http.VERSION_HEADER,
    });
    expect(table['MOST_SESSION_ID']).toBe(http.MOST_SESSION_ID);
});

test('the most places a failure names are the Rust crate’s', () => {
    expect(table['MOST_PLACES']).toBe(MOST_PLACES);
});

test('the default limits are the Rust crate’s', () => {
    const limits = new Limits();
    expect(table['LIMITS']).toEqual({
        batch: limits.mostBatch(),
        bytes: limits.mostBytes(),
        depth: limits.mostDepth(),
        entries: limits.mostEntries(),
        events: limits.mostEvents(),
        held: limits.mostHeld(),
        name: limits.mostName(),
        page: limits.mostPage(),
        pending: limits.mostPending(),
        uri: limits.mostUri(),
    });
    expect(table['LIMITS']).toEqual({
        batch: Limits.BATCH,
        bytes: Limits.BYTES,
        depth: Limits.DEPTH,
        entries: Limits.ENTRIES,
        events: Limits.EVENTS,
        held: Limits.HELD,
        name: Limits.NAME,
        page: Limits.PAGE,
        pending: Limits.PENDING,
        uri: Limits.URI,
    });
});

test('each reason and the status it is refused with are the Rust crate’s', () => {
    const reasons = table['REASONS'] as Readonly<Record<string, number | null>>;
    expect(Object.keys(reasons).sort()).toEqual([...REASONS].sort());
    expect(REASONS.map((reason) => [reason, statusOf(reason) ?? null])).toEqual(
        REASONS.map((reason) => [reason, reasons[reason]]),
    );
});
