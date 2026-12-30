import { Address, Range } from '@nightworksio/lunarlight-ip';
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    END_TO_END,
    type Forwarding,
    HOP_BY_HOP,
    endToEnd,
    forwardedClient,
} from '../src/index.ts';

const PROXY = '10.80.96.3';

/** The address of a client whose proxies write `values` in `forwarding`, `ranges` trusted. */
function client(
    peer: string,
    forwarding: Forwarding,
    values: readonly string[],
    ranges: readonly string[] = [`${PROXY}/32`],
) {
    return forwardedClient(
        Address.read(peer),
        values.map((value) => [forwarding, value] as const),
        forwarding,
        ranges.map((range) => Range.read(range)),
    );
}

function listed(peer: string, ...values: string[]): string {
    return client(peer, 'X-Forwarded-For', values).address.toString();
}

test('the client is whoever connected where that is not a trusted proxy', () => {
    expect(listed('192.168.1.20', '1.2.3.4')).toBe('192.168.1.20');
    expect(client(PROXY, 'X-Forwarded-For', ['1.2.3.4'], []).address.toString()).toBe(PROXY);
});

test('a trusted proxy is believed for the rightmost entry it sent, and the walk goes on', () => {
    expect(listed(PROXY, '6.6.6.6, 192.168.1.20')).toBe('192.168.1.20');
    expect(listed(PROXY, '6.6.6.6', '192.168.1.21 , ')).toBe('192.168.1.21');
    expect(listed(PROXY, '[fe80::1]:51000')).toBe('fe80::1');
    expect(listed(PROXY, '192.168.1.20:443')).toBe('192.168.1.20');
    expect(listed('::ffff:10.80.96.3', '::ffff:192.168.1.20')).toBe('192.168.1.20');
    const walked = client(
        '10.0.0.1',
        'X-Forwarded-For',
        ['6.6.6.6, 192.0.2.7, 10.0.0.2'],
        ['10.0.0.0/8'],
    );
    expect(walked.address.toString()).toBe('192.0.2.7');
});

test('an entry naming nobody readable stops the walk at the hop before it', () => {
    for (const value of ['', ' , ', 'unknown', '[::1', '1.2.3.4:', '1.2.3.4:_x', 'fe80::1%eth0']) {
        expect(listed(PROXY, value), JSON.stringify(value)).toBe(PROXY);
    }
    expect(listed(PROXY)).toBe(PROXY);
});

test('a forwarded element names its client with the scheme and host it asked for', () => {
    const named = client(
        '10.0.0.1',
        'Forwarded',
        ['for=192.0.2.60;proto=HTTPS;host="a.example:8443"'],
        ['10.0.0.0/8'],
    );
    expect([named.address.toString(), named.proto, named.host]).toEqual([
        '192.0.2.60',
        'https',
        'a.example:8443',
    ]);
    const quoted = client(
        '10.0.0.1',
        'Forwarded',
        ['for="[2001:db8::17]:4711";host="[::1]"'],
        ['10.0.0.0/8'],
    );
    expect([quoted.address.toString(), quoted.proto, quoted.host]).toEqual([
        '2001:db8::17',
        undefined,
        '[::1]',
    ]);
});

test('a forwarded element that cannot be read stops the walk, and what follows it is read', () => {
    const address = (...values: string[]) =>
        client('10.0.0.1', 'Forwarded', values, ['10.0.0.0/8']).address.toString();
    for (const value of [
        'for=unknown',
        'for="_hidden:80"',
        'for=192.0.2.43:80',
        'for=192.0.2.43;for=192.0.2.44',
        'for=192.0.2.43;proto=1http',
        'for=192.0.2.43;host="a_b.example"',
        'for=192.0.2.43;host="[1.2.3.4]"',
        'for=192.0.2.43 ;proto=http',
        'for="192.0.2.43',
        'proto=https',
    ]) {
        expect(address(`for=192.0.2.9, ${value}`), value).toBe('10.0.0.1');
    }
    expect(address('for=junk, for=192.0.2.7')).toBe('192.0.2.7');
    expect(address('for="a\\",b", for=192.0.2.7')).toBe('192.0.2.7');
    expect(address('for="6.6.6.6, for=192.0.2.7')).toBe('10.0.0.1');
    expect(address('for="6.6.6.6', 'for=192.0.2.7')).toBe('192.0.2.7');
    expect(address(';;for=192.0.2.43;')).toBe('192.0.2.43');
});

test('only the header the caller names is read', () => {
    const headers = [
        ['Forwarded', 'for=6.6.6.6'],
        ['X-Forwarded-For', '192.0.2.7'],
    ] as const;
    const by = (forwarding: Forwarding) =>
        forwardedClient(Address.read('10.0.0.1'), headers, forwarding, [
            Range.read('10.0.0.0/8'),
        ]).address.toString();
    expect(by('X-Forwarded-For')).toBe('192.0.2.7');
    expect(by('Forwarded')).toBe('6.6.6.6');
});

test('the headers of one connection are dropped', () => {
    expect(
        endToEnd([
            ['Host', 'a.example'],
            ['Connection', 'keep-alive, X-Hop , , Not A Token'],
            ['connection', 'close'],
            ['x-hop', '1'],
            ['Close', 'named'],
            ['Proxy-Connection', 'keep-alive'],
            ['TE', 'trailers'],
            ['Accept', '*/*'],
        ]),
    ).toEqual([
        ['Host', 'a.example'],
        ['Accept', '*/*'],
    ]);
    expect(HOP_BY_HOP).toHaveLength(9);
});

test('the headers of one connection and those a proxy passes on are the crate’s', () => {
    expect({ END_TO_END, HOP_BY_HOP }).toEqual(tables('http')['PROXY']);
});

test('what the server behind decides by is passed on whatever Connection lists', () => {
    const sent = END_TO_END.map((name) => [name, '1'] as const);
    expect(
        endToEnd([
            ['Connection', END_TO_END.join(', ').toUpperCase()],
            ...sent,
            ['X-Hop', '1'],
            ['Connection', 'x-hop'],
        ]),
    ).toEqual(sent);
});

/** The client a trusted proxy names in the `Forwarded` field `value`, or the proxy where it names none. */
const forwardedBy = (value: string) => client(PROXY, 'Forwarded', [value]).address.toString();

test('a connection drops keep-alive and what Connection lists, and only that', () => {
    expect(
        endToEnd([
            ['Keep-Alive', 'timeout=5'],
            ['X-A', 'x-b'],
            ['X-B', '1'],
            ['Connection', ' , x y'],
            ['', '2'],
            ['x y', '3'],
        ]),
    ).toEqual([
        ['X-A', 'x-b'],
        ['X-B', '1'],
        ['', '2'],
        ['x y', '3'],
    ]);
});

test('a Forwarded element ends at its comma, after any space or tab, and may end in empty pairs', () => {
    expect(forwardedBy('for=1.2.3.4 x')).toBe(PROXY);
    expect(forwardedBy('for=1.2.3.4 for=5.6.7.8')).toBe(PROXY);
    expect(forwardedBy('for=1.2.3.4\t')).toBe('1.2.3.4');
    for (const ending of [';', '; ', ';\t', ';,']) {
        expect(forwardedBy(`for=1.2.3.4${ending}`), ending).toBe('1.2.3.4');
    }
    expect(forwardedBy('for=1.2.3.4;proto;https')).toBe(PROXY);
    expect(forwardedBy('for=1.2.3.4;proto="ht tp"')).toBe(PROXY);
    expect(forwardedBy('for=1.2.3.4, x="a\\",b')).toBe(PROXY);
});

test('a node is an address and a port, an obfuscated one whole', () => {
    expect(forwardedBy('for="[::1"')).toBe(PROXY);
    expect(forwardedBy('for="[::1]:80"')).toBe('::1');
    expect(forwardedBy('for="1.2.3.4:_ab"')).toBe('1.2.3.4');
    expect(forwardedBy('for="1.2.3.4:_ab!"')).toBe(PROXY);
    expect(forwardedBy('for="1.2.3.4:_!_a"')).toBe(PROXY);
    expect(forwardedBy('for=1.2.3.4;host="[::1]:8080"')).toBe('1.2.3.4');
    expect(forwardedBy('for=1.2.3.4;host=api.example')).toBe('1.2.3.4');
    expect(forwardedBy('for=1.2.3.4;host="[a]"')).toBe(PROXY);
});
