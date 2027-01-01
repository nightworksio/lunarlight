// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { HostNameError } from '../src/host.ts';
import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.baseCharacter(),
        'the URL holds a character a URL writes encoded',
        'http.base.character',
        {},
    ],
    [
        messages.baseHostNotAscii(),
        'the URL has a host past ASCII: write it in its ASCII form (xn--), which lunarlight-idna gives',
        'http.base.host_not_ascii',
        {},
    ],
    [messages.baseScheme(), 'the URL is neither https nor http', 'http.base.scheme', {}],
    [
        messages.basePlain(),
        'the URL is plain http to a host it may not be sent to',
        'http.base.plain',
        {},
    ],
    [messages.baseLogin(), 'the URL has a login in it', 'http.base.login', {}],
    [
        messages.baseHost(),
        'the URL has no host that every reader finds, or a port that is not a number up to 65535',
        'http.base.host',
        {},
    ],
    [messages.baseQuery(), 'the URL has a query', 'http.base.query', {}],
    [messages.baseFragment(), 'the URL has a fragment', 'http.base.fragment', {}],
    [
        messages.credentialRefused(),
        'the credential is empty, or holds a character its header cannot carry as it is written',
        'http.credential.refused',
        {},
    ],
    [
        messages.explainedCredentialWhat(),
        'A credential could not be carried in a header as it is.',
        'http.explained.credential.what',
        {},
    ],
    [
        messages.explainedCredentialMeans(),
        'No request carries it, so it is sent nowhere.',
        'http.explained.credential.means',
        {},
    ],
    [
        messages.explainedCredentialTodo(),
        'Give it as it was issued, of printable ASCII and spaces with no space or line end at either end, as the detail says.',
        'http.explained.credential.todo',
        {},
    ],
    [
        messages.nameRefused(),
        'the name is empty or holds a character its header has no place for',
        'http.name.refused',
        {},
    ],
    [
        messages.unansweredUnsendable('x-url', 'x-reason'),
        'x-url cannot be sent as it is written: x-reason',
        'http.unanswered.unsendable',
        { url: null, reason: null },
    ],
    [
        messages.unansweredRefused('x-url', 'x-reason'),
        'x-url may not be reached: x-reason',
        'http.unanswered.refused',
        { url: null, reason: null },
    ],
    [
        messages.unansweredUnconnected('x-url', 'x-reason'),
        'x-url could not be reached: x-reason',
        'http.unanswered.unconnected',
        { url: null, reason: null },
    ],
    [
        messages.unansweredBroken('x-url', 'x-reason'),
        'x-url broke off before it answered: x-reason',
        'http.unanswered.broken',
        { url: null, reason: null },
    ],
    [
        messages.unansweredTimedOut('x-url', 'x-reason'),
        'x-url did not answer in time: x-reason',
        'http.unanswered.timed_out',
        { url: null, reason: null },
    ],
    [
        messages.answerLimit(within, 1),
        'within, which is 1 byte',
        'http.answer.limit',
        { fault: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.answerLimit(within, 4096),
        'within, which is 4096 bytes',
        'http.answer.limit',
        { fault: { id: 'acme.within', arguments: {} }, most: 4096 },
    ],
    [
        messages.answerStatus(within, 503),
        'within (503)',
        'http.answer.status',
        { fault: { id: 'acme.within', arguments: {} }, status: 503 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test("an error of a host's name carries the id and the arguments of what it says", () => {
    expect(JSON.stringify(new HostNameError('numeric', 4).said)).toBe(
        '{"id":"said.joined.at_byte","arguments":{"what":{"id":"idna.host.numeric","arguments":{}},"at":4}}',
    );
});
