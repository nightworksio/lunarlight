// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.refusedMalformed('w1'),
        'the w1 is not in its form',
        'openid.refused.malformed',
        { what: 'w1' },
    ],
    [
        messages.refusedWrongSignature(),
        'no key verifies the token',
        'openid.refused.wrong_signature',
        {},
    ],
    [
        messages.refusedOutsideTolerance(within),
        "the token's time is not accepted: it within",
        'openid.refused.outside_tolerance',
        { timing: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.refusedUnusableKey(),
        "a key is not written the way the issuer's keys are written",
        'openid.refused.unusable_key',
        {},
    ],
    [
        messages.refusedUnknownKey(),
        'the token names a key that is not known here',
        'openid.refused.unknown_key',
        {},
    ],
    [
        messages.refusedAlgorithm(),
        'the token is signed with an algorithm that is not accepted',
        'openid.refused.algorithm',
        {},
    ],
    [
        messages.refusedCritical(),
        'the token marks a member of its header as critical, an extension that is not understood',
        'openid.refused.critical',
        {},
    ],
    [
        messages.refusedUnfitKey(),
        'the key the token names is not one for its algorithm, or is shorter than the RSA keys the rules take',
        'openid.refused.unfit_key',
        {},
    ],
    [
        messages.refusedWrongIssuer(),
        'the token was issued by someone else',
        'openid.refused.wrong_issuer',
        {},
    ],
    [
        messages.refusedWrongAudience(),
        'the token was issued for someone else',
        'openid.refused.wrong_audience',
        {},
    ],
    [
        messages.refusedWrongNonce(),
        'the token was issued for another sign-in',
        'openid.refused.wrong_nonce',
        {},
    ],
    [
        messages.refusedStaleSignIn(),
        'the token says the user signed in longer ago than is accepted',
        'openid.refused.stale_sign_in',
        {},
    ],
    [
        messages.refusedWrongClaim('w1'),
        'the token carries no accepted value of the claim w1',
        'openid.refused.wrong_claim',
        { what: 'w1' },
    ],
    [messages.timingExpired(), 'has expired', 'openid.timing.expired', {}],
    [messages.timingNotYet(), 'is not valid yet', 'openid.timing.not_yet', {}],
    [
        messages.timingIssuedAhead(),
        'was issued ahead of this clock',
        'openid.timing.issued_ahead',
        {},
    ],
    [messages.timingBackward(), 'expires before it was issued', 'openid.timing.backward', {}],
    [
        messages.timingTooLong(),
        'is valid for longer than is accepted',
        'openid.timing.too_long',
        {},
    ],
    [messages.timingNoExpiry(), 'says no time it expires', 'openid.timing.no_expiry', {}],
    [messages.timingNoIssue(), 'says no time it was issued', 'openid.timing.no_issue', {}],
    [
        messages.timingNotWhole(),
        'says a time that is not a whole number of seconds from 1970',
        'openid.timing.not_whole',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
