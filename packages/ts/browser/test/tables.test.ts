// Every bound, every name and the measuring function are the Rust crate's, as the crate's own test
// writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import * as browser from '../src/index.ts';

test('the constants are the Rust crate’s', () => {
    const limits = new browser.Limits();
    const { bidi, cdp } = browser;
    // The close code is the driven run's, which is Rust's alone.
    expect(tables('browser')).toMatchObject({
        DESTROYED: bidi.DESTROYED,
        HELD: [...cdp.HELD],
        KEYS: [...cdp.KEYS],
        LEAST_SCALE: browser.LEAST_SCALE,
        LIMITS: { bytes: limits.mostBytes(), depth: limits.mostDepth() },
        MARKER: browser.MARKER,
        MOST_COORDINATE: browser.MOST_COORDINATE,
        MOST_ELEMENTS: browser.MOST_ELEMENTS,
        MOST_MARKER: browser.MOST_MARKER,
        MOST_NAME: browser.MOST_NAME,
        MOST_PAGES: browser.MOST_PAGES,
        MOST_REACHED: cdp.MOST_REACHED,
        MOST_SCALE: browser.MOST_SCALE,
        MOST_SIDE: browser.MOST_SIDE,
        MOST_URL: browser.MOST_URL,
        PROTOCOLS: browser.PROTOCOLS,
        REASONS: browser.REASONS.map((reason) => [reason, browser.SAYS[reason]]),
        SCALE: browser.SCALE,
        SCRIPT: browser.SCRIPT,
        SIGNATURE: browser.SIGNATURE,
        SKIPPED: browser.SKIPPED,
        VIEWPORT: browser.VIEWPORT,
        WAITS: browser.WAITS.map((wait) => [wait, cdp.LIFECYCLE[wait], bidi.READINESS[wait]]),
        WITHIN: browser.WITHIN,
        WORLD: browser.WORLD,
    });
    expect(Object.keys(tables('browser'))).toHaveLength(26);
    expect({ bytes: browser.BYTES, depth: browser.DEPTH }).toEqual(tables('browser')['LIMITS']);
});
