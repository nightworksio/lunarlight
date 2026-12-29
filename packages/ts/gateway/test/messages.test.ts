// Each message this package says, its English, its id and what of it leaves as JSON: the platform's
// word is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [messages.reasonUnreadable(), 'the frame is not JSON', 'gateway.reason.unreadable', {}],
    [
        messages.reasonTooLarge(),
        'the frame is longer than the session reads',
        'gateway.reason.too_large',
        {},
    ],
    [
        messages.reasonTooDeep(),
        'the frame nests deeper than the session reads',
        'gateway.reason.too_deep',
        {},
    ],
    [messages.reasonRepeated(), 'the frame names a member twice', 'gateway.reason.repeated', {}],
    [
        messages.reasonMalformed(),
        'the frame is not written as the platform writes one',
        'gateway.reason.malformed',
        {},
    ],
    [
        messages.reasonClosed(),
        'the platform closed the connection, and reconnecting cannot help',
        'gateway.reason.closed',
        {},
    ],
    [
        messages.reasonDisabled(),
        'Socket Mode is turned off for the app',
        'gateway.reason.disabled',
        {},
    ],
    [
        messages.reasonRefused(),
        'the platform refused the token or the request for a connection',
        'gateway.reason.refused',
        {},
    ],
    [
        messages.reasonUnreachable(),
        'the request for a connection may not reach its host',
        'gateway.reason.unreachable',
        {},
    ],
    [
        messages.reasonOutside(),
        'the platform named an address outside the domains the session may connect to',
        'gateway.reason.outside',
        {},
    ],
    [
        messages.reasonBadUrl(),
        'the URL is not a wss address with a host',
        'gateway.reason.bad_url',
        {},
    ],
    [
        messages.reasonBadAgent(),
        'the User-Agent is empty, or holds a byte its header cannot carry',
        'gateway.reason.bad_agent',
        {},
    ],
    [
        messages.reasonNotReady(),
        'there is no connection ready to send on',
        'gateway.reason.not_ready',
        {},
    ],
    [
        messages.reasonBadPayload(),
        'what was to be sent is not JSON',
        'gateway.reason.bad_payload',
        {},
    ],
    [
        messages.reasonOversized(),
        'what was to be sent is longer than the platform takes',
        'gateway.reason.oversized',
        {},
    ],
    [messages.reasonReserved(), 'the session sends that itself', 'gateway.reason.reserved', {}],
    [
        messages.reasonLimited(),
        "sending more now would pass the platform's rate limit",
        'gateway.reason.limited',
        {},
    ],
    [
        messages.partAt(within, 7),
        'within, at byte 7',
        'gateway.part.at',
        { what: { id: 'acme.within', arguments: {} }, at: 7 },
    ],
    [
        messages.partCode(within, 4004),
        'within, with close code 4004',
        'gateway.part.code',
        { what: { id: 'acme.within', arguments: {} }, code: 4004 },
    ],
    [
        messages.partStatus(within, 200),
        'within, with status 200',
        'gateway.part.status',
        { what: { id: 'acme.within', arguments: {} }, status: 200 },
    ],
    [
        messages.partSaid(within, 'invalid_auth'),
        'within, saying invalid_auth',
        'gateway.part.said',
        { what: { id: 'acme.within', arguments: {} }, said: null },
    ],
    [
        messages.partWait(within, 1501),
        'within, for 1501 ms more',
        'gateway.part.wait',
        { what: { id: 'acme.within', arguments: {} }, millis: 1501 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
