// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Sentence } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { Dial } from '../src/dial.ts';
import { FrameError } from '../src/frame.ts';
import * as messages from '../src/messages.ts';
import { NotASocket } from '../src/place.ts';

/** A message within another. */
const within = new Sentence('acme.within', 'within');

test.each([
    [
        messages.dialHost(within),
        'the host is neither an address nor a host name: within',
        'socket.dial.host',
        { reason: { id: 'acme.within', arguments: {} } },
    ],
    [messages.dialPort(), 'port 0 is no port a connection is made to', 'socket.dial.port', {}],
    [messages.urlScheme(), 'it is no ws: or wss: URL', 'socket.url.scheme', {}],
    [
        messages.urlUser(),
        'it names a user, and a credential goes in a header',
        'socket.url.user',
        {},
    ],
    [messages.urlHost(), 'its host cannot be read', 'socket.url.host', {}],
    [messages.urlPort(), 'its port cannot be read', 'socket.url.port', {}],
    [
        messages.urlTarget(),
        'its path or query cannot be sent as it is written',
        'socket.url.target',
        {},
    ],
    [
        messages.faultProtocol(within),
        'the other side broke the WebSocket protocol: within',
        'socket.fault.protocol',
        { reason: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.faultNotText(),
        'the other side sent text that is not UTF-8',
        'socket.fault.not_text',
        {},
    ],
    [
        messages.faultTooLong(),
        'the other side sent a message longer than is taken',
        'socket.fault.too_long',
        {},
    ],
    [
        messages.brokenExtended(),
        'a frame has a bit set that no extension agreed on',
        'socket.broken.extended',
        {},
    ],
    [
        messages.brokenUnmasked(),
        'a frame from the client is not masked',
        'socket.broken.unmasked',
        {},
    ],
    [messages.brokenMasked(), 'a frame from the server is masked', 'socket.broken.masked', {}],
    [
        messages.brokenUnbegun(),
        'a frame goes on with a message that was never begun',
        'socket.broken.unbegun',
        {},
    ],
    [messages.brokenOpcode(), "a frame's opcode is one kept for later", 'socket.broken.opcode', {}],
    [
        messages.brokenFragmented(),
        'a control frame is cut into fragments',
        'socket.broken.fragmented',
        {},
    ],
    [
        messages.brokenLongControl(),
        'a control frame is longer than 125 bytes',
        'socket.broken.long_control',
        {},
    ],
    [
        messages.brokenUnfinished(),
        'a message is begun before the one going on has ended',
        'socket.broken.unfinished',
        {},
    ],
    [
        messages.brokenLongLength(),
        "a frame's length is written longer than it needs",
        'socket.broken.long_length',
        {},
    ],
    [
        messages.brokenHighBit(),
        "a frame's length has its highest bit set",
        'socket.broken.high_bit',
        {},
    ],
    [messages.brokenCutCode(), "a close's code is cut short", 'socket.broken.cut_code', {}],
    [
        messages.brokenUnsentCode(),
        'a close carries a code that is never sent',
        'socket.broken.unsent_code',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

/** What `dial` is refused with, as JSON. */
function refused(dial: () => Dial): string {
    try {
        dial();
    } catch (error) {
        return JSON.stringify((error as { said: unknown }).said);
    }
    return 'nothing';
}

test('an error carries the id and the arguments of what it says', () => {
    expect(new NotASocket('user').said.id).toBe('socket.url.user');
    expect(new FrameError('too_long').said.id).toBe('socket.fault.too_long');
    expect(JSON.stringify(new FrameError('protocol', messages.brokenMasked()).said)).toBe(
        '{"id":"socket.fault.protocol","arguments":{"reason":{"id":"socket.broken.masked","arguments":{}}}}',
    );
    expect(refused(() => Dial.plain('example.com', 0))).toBe(
        '{"id":"socket.dial.port","arguments":{}}',
    );
    expect(refused(() => Dial.plain('a..b', 25))).toBe(
        '{"id":"socket.dial.host","arguments":{"reason":{"id":"said.joined.at_byte","arguments":{"what":{"id":"idna.host.empty_label","arguments":{}},"at":2}}}}',
    );
});
