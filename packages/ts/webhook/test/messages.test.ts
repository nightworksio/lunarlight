// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.refusedMissing('w1'),
        'the delivery carries no w1',
        'webhook.refused.missing',
        { what: 'w1' },
    ],
    [
        messages.refusedRepeated('w1'),
        'the delivery carries w1 more than once',
        'webhook.refused.repeated',
        { what: 'w1' },
    ],
    [
        messages.refusedMalformed('w1'),
        "the delivery's w1 is not in its form",
        'webhook.refused.malformed',
        { what: 'w1' },
    ],
    [
        messages.refusedWrongSignature(),
        'no key verifies the delivery',
        'webhook.refused.wrong_signature',
        {},
    ],
    [
        messages.refusedOutsideTolerance(within),
        "the delivery's time is not accepted: it within",
        'webhook.refused.outside_tolerance',
        { timing: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.refusedReplayed(),
        'the delivery was accepted before',
        'webhook.refused.replayed',
        {},
    ],
    [
        messages.refusedUnidentified(),
        'nothing signed in the delivery says which delivery it is',
        'webhook.refused.unidentified',
        {},
    ],
    [
        messages.refusedUnkept(within),
        'whether the delivery was accepted before could not be kept: within',
        'webhook.refused.unkept',
        { reason: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.refusedNoKey(),
        'there is no key to verify the delivery with',
        'webhook.refused.no_key',
        {},
    ],
    [
        messages.refusedUnusableKey(),
        'a key is not written the way this vendor writes its keys',
        'webhook.refused.unusable_key',
        {},
    ],
    [
        messages.refusedUnknownKey(),
        'the delivery names a key that is not known here',
        'webhook.refused.unknown_key',
        {},
    ],
    [
        messages.refusedUnaddressed(),
        'the vendor signs the address it sends to, which was not given',
        'webhook.refused.unaddressed',
        {},
    ],
    [
        messages.refusedAlgorithm(),
        'the token is signed with an algorithm that is not accepted',
        'webhook.refused.algorithm',
        {},
    ],
    [
        messages.refusedCritical(),
        'the token marks a member of its header as critical, an extension that is not understood',
        'webhook.refused.critical',
        {},
    ],
    [
        messages.refusedUnfitKey(),
        'the key the token names is not one for its algorithm, or is shorter than the RSA keys the rules take',
        'webhook.refused.unfit_key',
        {},
    ],
    [
        messages.refusedWrongIssuer(),
        'the token was issued by someone else',
        'webhook.refused.wrong_issuer',
        {},
    ],
    [
        messages.refusedWrongAudience(),
        'the token was issued for someone else',
        'webhook.refused.wrong_audience',
        {},
    ],
    [
        messages.refusedWrongAccount(),
        'the token was issued to another account',
        'webhook.refused.wrong_account',
        {},
    ],
    [
        messages.refusedWrongNonce(),
        'the token was issued for another sign-in',
        'webhook.refused.wrong_nonce',
        {},
    ],
    [
        messages.refusedStaleSignIn(),
        'the token says the user signed in longer ago than is accepted',
        'webhook.refused.stale_sign_in',
        {},
    ],
    [
        messages.refusedWrongClaim('w1'),
        'the token carries no accepted value of the claim w1',
        'webhook.refused.wrong_claim',
        { what: 'w1' },
    ],
    [
        messages.timingExpired(),
        'was signed too long ago, or has expired',
        'webhook.timing.expired',
        {},
    ],
    [messages.timingNotYet(), 'is not valid yet', 'webhook.timing.not_yet', {}],
    [
        messages.timingIssuedAhead(),
        'was signed or issued ahead of this clock',
        'webhook.timing.issued_ahead',
        {},
    ],
    [messages.timingBackward(), 'expires before it was issued', 'webhook.timing.backward', {}],
    [
        messages.timingTooLong(),
        'is valid for longer than is accepted',
        'webhook.timing.too_long',
        {},
    ],
    [messages.timingNoExpiry(), 'says no time it expires', 'webhook.timing.no_expiry', {}],
    [messages.timingNoIssue(), 'says no time it was issued', 'webhook.timing.no_issue', {}],
    [
        messages.timingNotWhole(),
        'says a time that is not a whole number of seconds from 1970',
        'webhook.timing.not_whole',
        {},
    ],
    [messages.seenFailed('r1'), 'r1', 'webhook.seen.failed', { reason: null }],
    [messages.seenUnanswered(), 'the store did not answer', 'webhook.seen.unanswered', {}],
    [messages.seenUnreadable(), "the store's answer cannot be read", 'webhook.seen.unreadable', {}],
    [messages.unsignedPresented(), 'the scheme signs nothing', 'webhook.unsigned.presented', {}],
    [
        messages.unsignedWrongKey(),
        'the key is not of the kind the scheme signs with',
        'webhook.unsigned.wrong_key',
        {},
    ],
    [messages.unsignedUnusableKey(), 'the key cannot be used', 'webhook.unsigned.unusable_key', {}],
    [
        messages.unsignedUnaddressed(),
        'the scheme signs the address, and none was given',
        'webhook.unsigned.unaddressed',
        {},
    ],
    [
        messages.unsignedNoId(),
        'the scheme signs an id, and none that can be signed was given',
        'webhook.unsigned.no_id',
        {},
    ],
    [
        messages.unsignedNoKeyId(),
        'the scheme signs the id of the key, and the key has none',
        'webhook.unsigned.no_key_id',
        {},
    ],
    [messages.unsignedTime(), 'the time is before 1970', 'webhook.unsigned.time', {}],
    [
        messages.unsignedEncoding(),
        'the scheme writes its signature as text',
        'webhook.unsigned.encoding',
        {},
    ],
    [
        messages.unsignedLabel(),
        'the scheme names its signatures by a label no delivery can carry',
        'webhook.unsigned.label',
        {},
    ],
    [
        messages.unsignedUnwritable(),
        'a header it would write cannot be written as one header',
        'webhook.unsigned.unwritable',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
