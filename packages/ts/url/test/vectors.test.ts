import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';
import { ACE_HOST, aceHost, answerable, differs } from './skipped.ts';

test('every vector of wpt/parse/, wpt/host/ and shown/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(35);
    const [kept, passed] = answerable(all);
    // Each passed over is named by ACE_HOST: an ASCII host with an `xn--` label the platform refuses.
    expect(passed).toBeLessThanOrEqual(776);
    expect(await failures(kept, answer)).toEqual([]);
});

test(`a case is passed over only where ${ACE_HOST}`, () => {
    // When the platform reads such a host as the standard does, nothing is passed over, and this
    // test says the skip can go.
    expect(URL.canParse('https://xn--/x')).toBe(false);
    expect(aceHost('a.XN--b') && aceHost('xn--') && !aceHost('a.b') && !aceHost('xn--é')).toBe(
        true,
    );
    expect(differs('wpt/host', 'example.com', 'https://example.com/x')).toBe(false);
    expect(differs('wpt/host', 'xn--', null)).toBe(false);
    expect(differs('shown', 'https://xn--/', 'https://xn--/')).toBe(false);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'shown', urls: [], more: 1 })).toThrow(
        'does not know how to answer more',
    );
});
