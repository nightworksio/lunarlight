import { expect, test } from 'vitest';

import { HostName, Listening, NotHere, staysHere } from '../src/index.ts';

/** What `listening` refuses a request with `headers` for, or nothing where it lets it through. */
function refused(listening: Listening, headers: readonly (readonly [string, string])[]) {
    try {
        listening.admits(headers);
        return undefined;
    } catch (error) {
        return (error as NotHere).kind;
    }
}

const host = (listening: Listening, value: string) => refused(listening, [['Host', value]]);

test('loopback names and addresses are here at the port, and nothing else is', () => {
    const here = Listening.here(8080);
    for (const value of [
        'localhost:8080',
        'LOCALHOST:8080',
        'localhost.:8080',
        'a.b.Localhost:8080',
        '127.8.9.1:8080',
        '[::1]:8080',
        '[::ffff:127.0.0.1]:8080',
    ]) {
        expect(host(here, value), value).toBeUndefined();
    }
    for (const value of [
        'attacker.example:8080',
        'notlocalhost:8080',
        'localhost:8081',
        'localhost',
        '192.168.1.20:8080',
        '[127.0.0.1]:8080',
        '[::2]:8080',
        'a_b.localhost:8080',
        '',
    ]) {
        expect(host(here, value), value).toBe('host');
    }
    expect(refused(here, [])).toBe('host');
    expect(here.port()).toBe(8080);
    expect(() => Listening.here(65_536)).toThrow(RangeError);
    expect(() => Listening.here(-1)).toThrow(RangeError);
    expect(() => Listening.here(1.5)).toThrow(RangeError);
});

test('a port left out is the scheme the API is served over', () => {
    expect(host(Listening.here(80), 'localhost')).toBeUndefined();
    expect(host(Listening.here(443).encrypted(), 'localhost')).toBeUndefined();
    expect(host(Listening.here(443), 'localhost')).toBe('host');
});

test('beyond this machine an address answers, and a name given answers anywhere', () => {
    const beyond = Listening.here(8443).beyond();
    expect(host(beyond, '192.168.1.20:8443')).toBeUndefined();
    expect(host(beyond, 'box.lan:8443')).toBe('host');
    const named = Listening.here(8443).named(HostName.of('Box.Home.example'));
    expect(host(named, 'box.home.example.:8443')).toBeUndefined();
    expect(host(named, '192.168.1.20:8443')).toBe('host');
});

test('held strictly, two addresses as they are written and the names are here, with their port', () => {
    const strict = Listening.here(80).strictly();
    for (const value of ['127.0.0.1:80', '[::1]:80', 'localhost:80', 'app.LocalHost.:80']) {
        expect(host(strict, value), value).toBeUndefined();
    }
    for (const value of [
        'localhost',
        'localhost.example:80',
        '127.0.0.2:80',
        '[::ffff:127.0.0.1]:80',
        '[0:0:0:0:0:0:0:1]:80',
        '127.0.0.1:81',
        '127.0.0.1',
    ]) {
        expect(host(strict, value), value).toBe('host');
    }
    expect(
        refused(strict, [
            ['Host', '127.0.0.1:80'],
            ['Origin', 'http://127.0.0.1'],
        ]),
    ).toBe('origin');
    const named = strict.named(HostName.of('box.home.example'));
    expect(host(named, 'box.home.example:80')).toBeUndefined();
    expect(host(named, 'box.home.example')).toBe('host');
    expect(host(strict.beyond(), '192.168.1.20:80')).toBeUndefined();
    expect(host(named, 'other.home.example:80')).toBe('host');
    expect(host(strict.beyond(), 'localhost:80')).toBeUndefined();
});

test('an origin names where the API listens, or is left out', () => {
    const here = Listening.here(8080);
    const origin = (value: string) =>
        refused(here, [
            ['Host', 'localhost:8080'],
            ['Origin', value],
        ]);
    expect(origin('HTTPS://localhost:8080')).toBeUndefined();
    for (const value of [
        'null',
        'ftp://localhost:8080',
        'http://localhost:8080/',
        'http://u@localhost:8080',
    ]) {
        expect(origin(value), value).toBe('origin');
    }
    expect(
        refused(here, [
            ['Host', 'localhost:8080'],
            ['Origin', 'http://localhost:8080'],
            ['origin', 'http://localhost:8080'],
        ]),
    ).toBe('origin');
});

test('a host and an origin are each asked on their own', () => {
    const here = Listening.here(8080);
    const kind = (ask: () => void) => {
        try {
            ask();
            return undefined;
        } catch (error) {
            return (error as NotHere).kind;
        }
    };
    const asked = (headers: readonly (readonly [string, string])[]) => [
        kind(() => {
            here.admitsHost(headers);
        }),
        kind(() => {
            here.admitsOrigin(headers);
        }),
    ];
    const host = ['Host', 'localhost:8080'] as const;
    const origin = ['Origin', 'http://[::1]:8080'] as const;
    const rebound = ['Host', 'a.example:8080'] as const;
    const elsewhere = ['Origin', 'https://a.example'] as const;
    expect(asked([host, origin])).toEqual([undefined, undefined]);
    expect(asked([host, elsewhere])).toEqual([undefined, 'origin']);
    expect(asked([rebound, origin])).toEqual(['host', undefined]);
    expect(asked([rebound, elsewhere])).toEqual(['host', 'origin']);
    // A `Host` has to be there, and an `Origin` does not.
    expect(asked([])).toEqual(['host', undefined]);
    expect(asked([host, host])).toEqual(['host', undefined]);
    expect(asked([origin, origin])).toEqual(['host', 'origin']);
});

test('a request with no Origin is held to its Sec-Fetch-Site', () => {
    const here = Listening.here(8080);
    const site = (sites: readonly string[]) =>
        refused(here, [
            ['Host', 'localhost:8080'],
            ...sites.map((value) => ['Sec-Fetch-Site', value] as const),
        ]);
    for (const crossed of [
        ['cross-site'],
        ['Cross-Site'],
        [' cross-site\t'],
        ['same-origin, cross-site'],
        ['none', 'cross-site'],
    ]) {
        expect(site(crossed), crossed.join('|')).toBe('origin');
    }
    for (const kept of [
        [],
        ['same-origin'],
        ['same-site'],
        ['none'],
        ['cross-sites'],
        ['cross-site-ish, x'],
        [''],
    ]) {
        expect(site(kept), kept.join('|')).toBeUndefined();
    }
    // Where there is an `Origin`, it is what is held, and its own names may be of two sites.
    const named = here.named(HostName.of('box.home.example'));
    expect(
        refused(named, [
            ['Host', 'box.home.example:8080'],
            ['Origin', 'http://localhost:8080'],
            ['Sec-Fetch-Site', 'cross-site'],
        ]),
    ).toBeUndefined();
});

test('a refusal says what named elsewhere, and holds no header', () => {
    const error = new NotHere('origin');
    expect([error.name, error.kind]).toEqual(['NotHere', 'origin']);
    expect(error.message).toBe(
        "the request's Origin, or its Sec-Fetch-Site, names no origin this listens at",
    );
});

test('a port is any of 16 bits, and the refusal says which was none', () => {
    expect(Listening.here(0).port()).toBe(0);
    expect(Listening.here(0xffff).port()).toBe(0xffff);
    expect(() => Listening.here(0x10000)).toThrow(new RangeError('65536 is no port'));
    expect(new NotHere('host').message).toBe(
        "the request's Host names no host this listens as, at its port",
    );
});

test('an Origin names its scheme before `://`, and a host in brackets is an address', () => {
    const listening = Listening.here(80).named(HostName.of('tps'));
    expect(
        refused(listening, [
            ['Host', 'tps'],
            ['Origin', 'https'],
        ]),
    ).toBe('origin');
    expect(host(Listening.here(80), '[::1]')).toBeUndefined();
    expect(host(Listening.here(80), '[127.0.0.1]')).toBe('host');
});

test('a URL stays here by the host it names', () => {
    for (const url of [
        'http://localhost',
        'http://localhost:4100/api?x',
        'HTTPS://LOCALHOST.:443/',
        'http://app.localhost/',
        'http://127.8.9.1/',
        'http://[::1]:4100/',
    ]) {
        expect(staysHere(url), url).toBe(true);
    }
    for (const url of [
        'https://notes.example/',
        'http://notlocalhost/',
        'http://192.168.1.20/',
        'http://[::2]/',
        'http://[127.0.0.1]/',
        'http://a_b.localhost/',
        'ftp://localhost/',
        'localhost:4100',
        '',
    ]) {
        expect(staysHere(url), url).toBe(false);
    }
});
