import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

/** How many items of the vectors have an ASCII host with an `xn--` label. */
const ACE_CASES = 990;
import { ACE_HOST, aceCase, aceHost, differs, parted } from './skipped.ts';

test('every vector of wpt/parse/, wpt/host/ and shown/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(35);
    const [kept, ace, count] = parted(all, aceCase);
    expect(count).toBe(ACE_CASES);
    expect(await failures(kept, answer)).toEqual([]);
    // Of the items of ACE_HOST, each this release of the platform takes is answered as the
    // standard answers it, and only those it refuses are passed over.
    const [taken] = parted(ace, differs);
    expect(await failures(taken, answer)).toEqual([]);
});

test(`a case is passed over only where ${ACE_HOST}`, () => {
    // Some releases of the platform read such a host as the standard does, and some refuse it: a
    // case is passed over on those that refuse it alone.
    const refused = !URL.canParse('https://xn--/x');
    expect(differs('wpt/host', 'xn--', 'https://xn--/x')).toBe(refused);
    expect(
        differs('wpt/parse', { input: 'https://a.xn--/', base: null }, { hostname: 'a.xn--' }),
    ).toBe(refused);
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
