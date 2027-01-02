// Each refusal and each timing, and the words of each, as the Rust crate declares and says them.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { type Kind, Refused, type Timing } from '../src/index.ts';
import { KINDS, TIMING_NAMES } from '../src/refused.ts';

test('the refusals and the timings are the Rust crate’s, and say what it says', () => {
    const rust = tables('openid');
    const refusals = rust['REFUSALS'] as [Kind, string][];
    expect(KINDS).toEqual(refusals.map(([kind]) => kind));
    const timings = rust['TIMINGS'] as [Timing, string][];
    expect(TIMING_NAMES).toEqual(timings.map(([timing]) => timing));
    for (const [kind, said] of refusals) {
        // The Rust crate's sentence holds `{what}` for the token's form or a claim, and `{timing}`
        // for the end of the sentence of a time that is not accepted.
        for (const [timing, ends] of timings) {
            const refused = new Refused(kind, '{what}', timing);
            expect(refused.message, kind).toBe(said.replace('{timing}', ends));
            expect(refused.timing).toBe(kind === 'outside_tolerance' ? timing : undefined);
        }
    }
});

test('a refusal names what it is about where it is about the form or a claim, and nothing else', () => {
    expect(new Refused('malformed', 'id_token').what).toBe('id_token');
    expect(new Refused('wrong_claim', 'repository').what).toBe('repository');
    expect(new Refused('wrong_claim').what).toBe('');
    for (const kind of KINDS.filter((one) => one !== 'malformed' && one !== 'wrong_claim')) {
        expect(new Refused(kind, 'id_token').what, kind).toBeUndefined();
    }
    // One given nothing to name names nothing, and a time that is not accepted for no reason given
    // has expired.
    expect(new Refused('malformed').message).toBe('the  is not in its form');
    const expired = new Refused('outside_tolerance');
    expect([expired.message, expired.timing]).toEqual([
        "the token's time is not accepted: it has expired",
        'expired',
    ]);
    expect(expired.name).toBe('Refused');
    expect(expired).toBeInstanceOf(Error);
    expect(JSON.stringify(new Refused('wrong_claim', 'repository').said)).toBe(
        JSON.stringify({ id: 'openid.refused.wrong_claim', arguments: { what: 'repository' } }),
    );
});
