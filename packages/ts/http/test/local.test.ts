import { expect, test } from 'vitest';

import { HostName, Listening, NotHere } from '../src/index.ts';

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

test('a refusal says what named elsewhere, and holds no header', () => {
    const error = new NotHere('origin');
    expect([error.name, error.kind]).toEqual(['NotHere', 'origin']);
    expect(error.message).toBe("the request's Origin names no origin this listens at");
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
