// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import { IpError } from '../src/error.ts';
import * as messages from '../src/messages.ts';

test.each([
    [messages.empty(), 'the text is empty', 'ip.empty', {}],
    [
        messages.tooLong(),
        'the text is longer than any address or range is written in',
        'ip.too_long',
        {},
    ],
    [
        messages.zone(),
        'the address names a zone, which means nothing off this machine',
        'ip.zone',
        {},
    ],
    [
        messages.address(),
        'the text is not an IPv4 or IPv6 address as one is written',
        'ip.address',
        {},
    ],
    [
        messages.prefix(),
        "the prefix is not a whole number from 0 to the address's bits, or from 96 for an IPv4-mapped one",
        'ip.prefix',
        {},
    ],
    [messages.hostBits(), 'the range has a bit set past its prefix', 'ip.host_bits', {}],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test('an error carries the id and the arguments of what it says', () => {
    expect(JSON.stringify(new IpError('host_bits').said)).toBe(
        '{"id":"ip.host_bits","arguments":{}}',
    );
});
