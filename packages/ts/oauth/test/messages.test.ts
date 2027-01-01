// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.reasonBadSetting(),
        'a value given for it cannot be sent as it is',
        'oauth.reason.bad_setting',
        {},
    ],
    [
        messages.reasonBadUrl(),
        'a URL is not one a credential may be sent to',
        'oauth.reason.bad_url',
        {},
    ],
    [messages.reasonRefused(), 'the service refused', 'oauth.reason.refused', {}],
    [
        messages.reasonRateLimited(),
        "the service's rate limit was reached",
        'oauth.reason.rate_limited',
        {},
    ],
    [messages.reasonBusy(), 'the service asked to be asked again later', 'oauth.reason.busy', {}],
    [messages.reasonTooLarge(), 'the answer is longer than is read', 'oauth.reason.too_large', {}],
    [
        messages.reasonMalformed(),
        'the answer is not written as its specification writes it',
        'oauth.reason.malformed',
        {},
    ],
    [
        messages.reasonTokenless(),
        'the answer holds no token or code that can be sent',
        'oauth.reason.tokenless',
        {},
    ],
    [
        messages.reasonWrongIssuer(),
        'the answer names another issuer than the one asked',
        'oauth.reason.wrong_issuer',
        {},
    ],
    [
        messages.reasonWrongResource(),
        'the metadata names another API than the one it was asked for',
        'oauth.reason.wrong_resource',
        {},
    ],
    [
        messages.reasonWrongState(),
        'the browser came back with another state than it was sent with',
        'oauth.reason.wrong_state',
        {},
    ],
    [messages.reasonUnsigned(), 'the assertion could not be signed', 'oauth.reason.unsigned', {}],
    [messages.reasonUnanswered(), 'nothing answered the request', 'oauth.reason.unanswered', {}],
    [
        messages.reasonUnknownKey(),
        'the provider publishes no key the token names',
        'oauth.reason.unknown_key',
        {},
    ],
    [
        messages.reasonUnfitKey(),
        'the provider publishes no key that fits how the token is signed',
        'oauth.reason.unfit_key',
        {},
    ],
    [
        messages.partLimit(within, 1),
        'within, which is 1 byte',
        'oauth.part.limit',
        { what: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.partLimit(within, 2),
        'within, which is 2 bytes',
        'oauth.part.limit',
        { what: { id: 'acme.within', arguments: {} }, most: 2 },
    ],
    [
        messages.partCode(within, 'c1'),
        'within: c1',
        'oauth.part.code',
        { what: { id: 'acme.within', arguments: {} }, code: null },
    ],
    [
        messages.partCodeAndNumber(within, 'c1', 2),
        'within: c1 (2)',
        'oauth.part.code_and_number',
        { what: { id: 'acme.within', arguments: {} }, code: null, number: 2 },
    ],
    [
        messages.partNumber(within, 2),
        'within: 2',
        'oauth.part.number',
        { what: { id: 'acme.within', arguments: {} }, number: 2 },
    ],
    [
        messages.partStatus(within, 2),
        'within, status 2',
        'oauth.part.status',
        { what: { id: 'acme.within', arguments: {} }, status: 2 },
    ],
    [
        messages.partWait(within, 2),
        'within, for 2s',
        'oauth.part.wait',
        { what: { id: 'acme.within', arguments: {} }, seconds: 2 },
    ],
    [
        messages.partEndpoint(within, 'e1'),
        'within, e1',
        'oauth.part.endpoint',
        { what: { id: 'acme.within', arguments: {} }, endpoint: 'e1' },
    ],
    [
        messages.namedFault(within, 'f1'),
        'within: f1',
        'oauth.named.fault',
        { what: { id: 'acme.within', arguments: {} }, fault: 'f1' },
    ],
    [
        messages.refusedMalformed(),
        'the access token is not written as its specification writes it',
        'oauth.refused.malformed',
        {},
    ],
    [
        messages.refusedWrongType(),
        'the token does not say it is an access token',
        'oauth.refused.wrong_type',
        {},
    ],
    [
        messages.refusedWrongAlgorithm(),
        'the access token is signed with an algorithm that is not accepted',
        'oauth.refused.wrong_algorithm',
        {},
    ],
    [
        messages.refusedWrongIssuer(),
        'the access token is of no issuer that is accepted',
        'oauth.refused.wrong_issuer',
        {},
    ],
    [
        messages.refusedBound(),
        'the access token is bound to a key, whose proof is not checked',
        'oauth.refused.bound',
        {},
    ],
    [
        messages.refusedWrongAudience(),
        'the access token is not meant for this API',
        'oauth.refused.wrong_audience',
        {},
    ],
    [messages.refusedExpired(), 'the access token has expired', 'oauth.refused.expired', {}],
    [
        messages.refusedNotYetValid(),
        'the access token is not valid yet',
        'oauth.refused.not_yet_valid',
        {},
    ],
    [
        messages.refusedUnknownKey(),
        'the access token names a key its issuer does not publish',
        'oauth.refused.unknown_key',
        {},
    ],
    [
        messages.refusedUnfitKey(),
        'the key the access token names does not fit how it is signed',
        'oauth.refused.unfit_key',
        {},
    ],
    [
        messages.refusedWrongSignature(),
        "the access token's signature is not its key's",
        'oauth.refused.wrong_signature',
        {},
    ],
    [
        messages.refusedInactive(),
        "the access token's issuer says it is not active",
        'oauth.refused.inactive',
        {},
    ],
    [
        messages.refusedInsufficientScope(),
        'the access token lacks a scope that is asked for',
        'oauth.refused.insufficient_scope',
        {},
    ],
    [
        messages.refusedUnchecked(within),
        'the access token could not be checked: within',
        'oauth.refused.unchecked',
        { reason: { id: 'acme.within', arguments: {} } },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
