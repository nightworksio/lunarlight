// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [
        messages.kindNoBase(),
        'the text has no scheme and nothing to resolve it against',
        'url.kind.no_base',
        {},
    ],
    [
        messages.kindHostMissing(),
        'the URL has no host where it needs one',
        'url.kind.host_missing',
        {},
    ],
    [messages.kindEmptyHost(), 'the host is empty', 'url.kind.empty_host', {}],
    [
        messages.kindForbiddenCodePoint(),
        'the host holds a character no host may hold',
        'url.kind.forbidden_code_point',
        {},
    ],
    [messages.kindIpv4(), 'the host ends in a number and is no IPv4 address', 'url.kind.ipv4', {}],
    [messages.kindIpv6(), 'the host in brackets is no IPv6 address', 'url.kind.ipv6', {}],
    [
        messages.kindDomain(messages.kindPort()),
        'the host is no domain: the port is not a number from 0 to 65535',
        'url.kind.domain',
        { fault: { id: 'url.kind.port', arguments: {} } },
    ],
    [messages.kindPort(), 'the port is not a number from 0 to 65535', 'url.kind.port', {}],
    [messages.kindTooLong(), 'the text is too long to be read as a URL', 'url.kind.too_long', {}],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
