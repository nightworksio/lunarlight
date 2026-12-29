// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { hostNameMessage } from '../src/bound.ts';
import * as names from '../src/host-name.ts';
import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [messages.hostAddress(), 'the host is not written as an address is', 'secret.host.address', {}],
    [
        messages.hostUnreached(),
        'the host has an A-label no client reaches',
        'secret.host.unreached',
        {},
    ],
    [
        messages.boundNotAHost(2, within, 3),
        'host number 2 a secret is bound to is not a name or an address on its own: within, at byte 3',
        'secret.bound.not_a_host',
        { place: 2, fault: { id: 'acme.within', arguments: {} }, at: 3 },
    ],
    [
        messages.misdirectedHostless(),
        'a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds',
        'secret.misdirected.hostless',
        {},
    ],
    [
        messages.misdirectedUnlisted('h1'),
        'a secret bound to hosts goes to no other, and h1 is not one of them',
        'secret.misdirected.unlisted',
        { host: 'h1' },
    ],
    [
        messages.misdirectedPlain('h1'),
        'a secret bound to hosts goes over https alone, and the request to h1 is plain http',
        'secret.misdirected.plain',
        { host: 'h1' },
    ],
    [
        messages.misdirectedNamed(within, 'n1'),
        'within, in the secret n1',
        'secret.misdirected.named',
        { refusal: { id: 'acme.within', arguments: {} }, name: 'n1' },
    ],
    [names.hostEmpty(), 'the host name is empty', 'idna.host.empty', {}],
    [names.hostTooLong(), 'the host name is longer than a name is', 'idna.host.too_long', {}],
    [names.hostEmptyLabel(), 'the host name has an empty label', 'idna.host.empty_label', {}],
    [
        names.hostLabelTooLong(),
        'the host name has a label longer than a label is',
        'idna.host.label_too_long',
        {},
    ],
    [
        names.hostCharacter(),
        'the host name holds a character other than a letter, digit, hyphen or dot',
        'idna.host.character',
        {},
    ],
    [
        names.hostHyphen(),
        'the host name has a label that begins or ends with a hyphen',
        'idna.host.hyphen',
        {},
    ],
    [
        names.hostNumeric(),
        'the host name ends in a number, which is read as an address',
        'idna.host.numeric',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test("each fault of a host's name is the message of its own name", () => {
    for (const fault of [
        'empty',
        'too_long',
        'empty_label',
        'label_too_long',
        'character',
        'hyphen',
        'numeric',
    ] as const) {
        expect(hostNameMessage(fault).said.id).toBe(`idna.host.${fault}`);
    }
});
