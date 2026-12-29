// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.partStatus(within, 3),
        'within with 3',
        'ci.part.status',
        { what: { id: 'acme.within', arguments: {} }, status: 3 },
    ],
    [
        messages.partSaid(within, 'x-answer'),
        'within: x-answer',
        'ci.part.said',
        { what: { id: 'acme.within', arguments: {} }, answer: null },
    ],
    [
        messages.partFault(within, within),
        'within: within',
        'ci.part.fault',
        { what: { id: 'acme.within', arguments: {} }, fault: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.partUnanswered(within, within),
        'within: within',
        'ci.part.unanswered',
        {
            what: { id: 'acme.within', arguments: {} },
            reason: { id: 'acme.within', arguments: {} },
        },
    ],
    [
        messages.partLimit(within, 1),
        'within, which is 1 byte',
        'ci.part.limit',
        { what: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.partLimit(within, 2),
        'within, which is 2 bytes',
        'ci.part.limit',
        { what: { id: 'acme.within', arguments: {} }, most: 2 },
    ],
    [
        messages.idTokenNoCi(),
        'no CI known here runs this job, so it has no ID token',
        'ci.id_token.no_ci',
        {},
    ],
    [
        messages.idTokenUnsupported('x-ci'),
        'x-ci hands a job no ID token in a way read here; name the variable that holds one',
        'ci.id_token.unsupported',
        { ci: 'x-ci' },
    ],
    [
        messages.idTokenUnnamedConnection('x-ci', 'x-variable'),
        'x-ci makes an ID token for a service connection; name it, or run the step in a task that sets x-variable',
        'ci.id_token.unnamed_connection',
        { ci: 'x-ci', variable: 'x-variable' },
    ],
    [
        messages.idTokenUnnamed('x-ci'),
        "x-ci holds an ID token in the variable the job's id_tokens names; name that variable",
        'ci.id_token.unnamed',
        { ci: 'x-ci' },
    ],
    [
        messages.idTokenNotSet('x-ci'),
        'x-ci set no variable that holds the ID token',
        'ci.id_token.not_set',
        { ci: 'x-ci' },
    ],
    [
        messages.idTokenNotMapped('x-ci', 'x-url', 'x-token'),
        "x-ci hands this step no x-url and x-token; map System.AccessToken into the step's environment",
        'ci.id_token.not_mapped',
        { ci: 'x-ci', url: 'x-url', token: 'x-token' },
    ],
    [
        messages.idTokenNotGranted('x-ci', 'x-url', 'x-token'),
        'x-ci hands this job no x-url and x-token; give the job write access to id-token in its permissions',
        'ci.id_token.not_granted',
        { ci: 'x-ci', url: 'x-url', token: 'x-token' },
    ],
    [
        messages.idTokenBadToken(within, 'x-ci'),
        'within, so no ID token is asked of x-ci',
        'ci.id_token.bad_token',
        { refusal: { id: 'acme.within', arguments: {} }, ci: 'x-ci' },
    ],
    [
        messages.idTokenAddress('x-ci'),
        'x-ci names an address for ID tokens that is refused',
        'ci.id_token.address',
        { ci: 'x-ci' },
    ],
    [
        messages.idTokenRefused('x-ci'),
        'x-ci refused the request for an ID token',
        'ci.id_token.refused',
        { ci: 'x-ci' },
    ],
    [
        messages.idTokenTooLong('x-ci'),
        'x-ci answered the request for an ID token with more than is read',
        'ci.id_token.too_long',
        { ci: 'x-ci' },
    ],
    [
        messages.idTokenUnanswered('x-ci'),
        'x-ci answered the request for an ID token with no token',
        'ci.id_token.unanswered',
        { ci: 'x-ci' },
    ],
    [
        messages.idTokenUnreadable('x-ci', 3),
        'the ID token from x-ci is no JWT of at most 3 bytes',
        'ci.id_token.unreadable',
        { ci: 'x-ci', most: 3 },
    ],
    [
        messages.idTokenAudience('x-ci'),
        'the ID token from x-ci is not meant for the audience asked',
        'ci.id_token.audience',
        { ci: 'x-ci' },
    ],
    [
        messages.idTokenUnreachable(),
        'the request for an ID token went unanswered',
        'ci.id_token.unreachable',
        {},
    ],
    [
        messages.explainedIdTokenWhat(),
        "The run's ID token could not be had.",
        'ci.explained.id_token.what',
        {},
    ],
    [
        messages.explainedIdTokenMeans(),
        'Nothing that takes the token is reached without it.',
        'ci.explained.id_token.means',
        {},
    ],
    [
        messages.explainedIdTokenOtherCi(),
        'Run the job on a CI that issues ID tokens, or name the variable that holds one.',
        'ci.explained.id_token.other_ci',
        {},
    ],
    [
        messages.explainedIdTokenGive(),
        "Give the job its ID token as its CI's documentation says, and name what the CI leaves to the job.",
        'ci.explained.id_token.give',
        {},
    ],
    [
        messages.explainedIdTokenAddress(),
        "Run the job where the CI's address for ID tokens is https, with no login in it.",
        'ci.explained.id_token.address',
        {},
    ],
    [
        messages.explainedIdTokenAudience(),
        'Ask for the audience the token is made for, or have the CI make it for the one asked.',
        'ci.explained.id_token.audience',
        {},
    ],
    [
        messages.explainedIdTokenAgain(),
        'Ask again; if the CI answers the same, read what it said.',
        'ci.explained.id_token.again',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
