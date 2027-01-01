// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [messages.wantedObject(), 'an object', 'cassette.wanted.object', {}],
    [messages.wantedList(), 'a list', 'cassette.wanted.list', {}],
    [messages.wantedTime(), 'a time in UTC and whole seconds', 'cassette.wanted.time', {}],
    [messages.wantedFailure(), 'a kind of failure', 'cassette.wanted.failure', {}],
    [
        messages.wantedAnswer(),
        'a request with either a response or a failure',
        'cassette.wanted.answer',
        {},
    ],
    [messages.wantedMethod(), 'a method', 'cassette.wanted.method', {}],
    [
        messages.wantedUrl(),
        'an absolute URL without a login or a fragment',
        'cassette.wanted.url',
        {},
    ],
    [messages.wantedMilliseconds(), 'a number of milliseconds', 'cassette.wanted.milliseconds', {}],
    [messages.wantedStatus(), 'a status code', 'cassette.wanted.status', {}],
    [messages.wantedFinalStatus(), 'a final status code', 'cassette.wanted.final_status', {}],
    [messages.wantedHeader(), 'a header, as `Name: value`', 'cassette.wanted.header', {}],
    [
        messages.wantedNoLength(),
        'without `Content-Length`, which an empty body alone has',
        'cassette.wanted.no_length',
        {},
    ],
    [
        messages.wantedNoEncoding(),
        'without `Content-Encoding`, which a text has not',
        'cassette.wanted.no_encoding',
        {},
    ],
    [messages.wantedTrue(), '`true`', 'cassette.wanted.true', {}],
    [messages.wantedPiece(), 'a piece of text', 'cassette.wanted.piece', {}],
    [messages.wantedBase64(), 'bytes in base64', 'cassette.wanted.base64', {}],
    [messages.wantedOmitted(), 'a reason to leave a body out', 'cassette.wanted.omitted', {}],
    [
        messages.wantedBody(),
        'a body in one of its forms: `text`, `base64` or `omitted`',
        'cassette.wanted.body',
        {},
    ],
    [
        messages.readTooLong(1),
        'the cassette is longer than 1 byte',
        'cassette.read.too_long',
        { limit: 1 },
    ],
    [
        messages.readTooLong(2),
        'the cassette is longer than 2 bytes',
        'cassette.read.too_long',
        { limit: 2 },
    ],
    [messages.readNotJson(), 'the cassette is not JSON', 'cassette.read.not_json', {}],
    [
        messages.readVersion(3, 4),
        'the cassette is of version 3, and this reads version 4 only',
        'cassette.read.version',
        { found: 3, version: 4 },
    ],
    [
        messages.readNoVersion(3),
        'the cassette says no version that is a whole number, and this reads version 3 only',
        'cassette.read.no_version',
        { version: 3 },
    ],
    [
        messages.readInvalid('x-place', within),
        'x-place in the cassette is not within',
        'cassette.read.invalid',
        { place: 'x-place', wanted: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.readMeant(within, 'x-meant'),
        'within; did you mean `x-meant`?',
        'cassette.read.meant',
        { what: { id: 'acme.within', arguments: {} }, meant: 'x-meant' },
    ],
    [
        messages.refusedLeak('x-places'),
        'the cassette would hold a credential:x-places',
        'cassette.refused.leak',
        { places: null },
    ],
    [messages.refusedRules('x-why'), 'x-why', 'cassette.refused.rules', { why: null }],
    [messages.placeUrl(3), 'exchange 3, in the URL', 'cassette.place.url', { exchange: 3 }],
    [
        messages.placeHeaderRequest(3, 'x-name'),
        'exchange 3, in a header of the request: x-name',
        'cassette.place.header.request',
        { exchange: 3, name: null },
    ],
    [
        messages.placeHeaderResponse(3, 'x-name'),
        'exchange 3, in a header of the response: x-name',
        'cassette.place.header.response',
        { exchange: 3, name: null },
    ],
    [
        messages.placeBodyRequest(3),
        'exchange 3, in the body of the request',
        'cassette.place.body.request',
        { exchange: 3 },
    ],
    [
        messages.placeBodyResponse(3),
        'exchange 3, in the body of the response',
        'cassette.place.body.response',
        { exchange: 3 },
    ],
    [
        messages.strayedDiffers('x-lines'),
        'what was asked is not what the cassette holdsx-lines',
        'cassette.strayed.differs',
        { lines: null },
    ],
    [
        messages.strayedUnmatched('x-request'),
        'asked, and not recorded: x-request',
        'cassette.strayed.unmatched',
        { request: null },
    ],
    [
        messages.strayedUnused('x-request', 3),
        'recorded, and not asked: x-request (exchange 3)',
        'cassette.strayed.unused',
        { request: null, exchange: 3 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
