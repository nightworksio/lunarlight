// What the vectors leave unasked: what a value shows of itself, the refusals of what no vector
// writes, and a socket read on after it is over.
import { inspect } from 'node:util';

import { textOf } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import {
    type Arrived,
    Dial,
    FrameError,
    Frames,
    Handshake,
    MESSAGE,
    NotADial,
    NotASocket,
    frame,
    unmasked,
} from '../src/index.ts';
import { brokenMasked } from '../src/messages.ts';

describe('frames', () => {
    test('a key is four bytes', () => {
        expect(() => frame('text', new Uint8Array(1), new Uint8Array(3))).toThrow(
            new RangeError('a key is four bytes'),
        );
        expect(frame('pong', new Uint8Array(0), Uint8Array.of(1, 2, 3, 4))).toEqual(
            Uint8Array.of(0x8a, 0x80, 1, 2, 3, 4),
        );
    });

    test('nothing is read once a close or a fault ended the socket', () => {
        const frames = new Frames();
        const arrived: Arrived[] = [];
        expect(frames.over).toBe(false);
        frames.feed(Uint8Array.of(0x88, 0x00, 0x81, 0x01, 0x61), arrived);
        expect(frames.over).toBe(true);
        frames.feed(Uint8Array.of(0x81, 0x01, 0x62), arrived);
        expect(arrived).toEqual([{ kind: 'close', code: undefined }]);

        const broken = Frames.fromClient();
        expect(() => {
            broken.feed(Uint8Array.of(0x81, 0x01), arrived);
        }).toThrow(FrameError);
        expect(broken.over).toBe(true);
        broken.feed(Uint8Array.of(0x81, 0x81, 0, 0, 0, 0, 0x61), arrived);
        expect(arrived).toHaveLength(1);
    });

    test('a fault says why in the words of every language, and holds nothing of what was sent', () => {
        const frames = new Frames(1);
        let thrown: unknown;
        try {
            frames.feed(Uint8Array.of(0x82, 0x02, 0x74, 0x6f), []);
        } catch (error) {
            thrown = error;
        }
        expect(thrown).toMatchObject({
            name: 'FrameError',
            kind: 'too_long',
            code: 1009,
            why: undefined,
            message: 'the other side sent a message longer than is taken',
        });
        expect(new FrameError('not_text').message).toBe(
            'the other side sent text that is not UTF-8',
        );
        const broken = new FrameError('protocol', brokenMasked());
        expect([broken.why, broken.message]).toEqual([
            'a frame from the server is masked',
            'the other side broke the WebSocket protocol: a frame from the server is masked',
        ]);
    });

    test('a message as long as the default is taken, and its frames fed in pieces', () => {
        const frames = Frames.fromClient();
        const arrived: Arrived[] = [];
        const written =
            frame('binary', new Uint8Array(70_000), Uint8Array.of(9, 8, 7, 6)) ?? new Uint8Array(0);
        frames.feed(written.subarray(0, 100), arrived);
        frames.feed(written.subarray(100), arrived);
        expect(arrived).toEqual([{ kind: 'binary', bytes: new Uint8Array(70_000) }]);
        expect(MESSAGE).toBe(16_777_216);
        expect(unmasked('close', new Uint8Array(126))).toBeUndefined();
    });
});

test('text is held to UTF-8 as every reader of it holds it', () => {
    // Each first and second byte, alone and followed by one and two bytes that go on with a
    // character: a text message of them is read where the bytes are UTF-8, and refused where not.
    const failed: string[] = [];
    for (let first = 0; first < 256; first++) {
        for (let second = 0; second < 256; second++) {
            for (const rest of [[], [0x80], [0x80, 0x80]]) {
                const bytes = Uint8Array.of(first, second, ...rest);
                const read = textOf(bytes) !== undefined;
                const arrived: Arrived[] = [];
                let taken = true;
                try {
                    new Frames().feed(Uint8Array.of(0x81, bytes.length, ...bytes), arrived);
                } catch {
                    taken = false;
                }
                if (taken !== read) {
                    failed.push(hex(bytes));
                }
            }
        }
    }
    expect(failed).toEqual([]);
});

describe('a handshake', () => {
    test('shows no secret, no header value and no path', () => {
        const handshake = new Handshake(
            SecretText.of('wss://example.com/?ticket=').andSecret(new Secret('t-1')),
        )
            .header('Authorization', new Secret('Bearer tok-4f9a'))
            .protocol('chat')
            .atMost(1024);
        const shown = JSON.stringify(handshake) + inspect(handshake) + String(handshake.url);
        expect(shown).not.toContain('t-1');
        expect(shown).not.toContain('tok-4f9a');
        expect(JSON.parse(JSON.stringify(handshake))).toEqual({
            url: 'wss://example.com/?[REDACTED]',
            headers: ['Authorization'],
            protocols: ['chat'],
            most: 1024,
            cleartext: false,
        });
        const place = handshake.place();
        expect(JSON.stringify(place)).toBe('{"secured":true,"host":"example.com","port":443}');
        expect(handshake.web().redacted()).toBe('https://example.com/?ticket=[REDACTED]');
    });

    test('shows no ticket given as plain text', () => {
        const handshake = new Handshake('wss://example.com/live?ticket=given').header('X-A', 'b');
        expect(JSON.parse(JSON.stringify(handshake))).toMatchObject({
            url: 'wss://example.com/live?[REDACTED]',
        });
        expect(inspect(handshake)).toMatch(/^Handshake \{/u);
        expect(inspect(handshake)).not.toContain('given');
    });

    test('shows no key given as a sub-protocol', () => {
        const handshake = new Handshake('wss://example.com/live')
            .protocol('realtime')
            .protocol('api-key.given');
        expect(JSON.parse(JSON.stringify(handshake))).toMatchObject({
            protocols: ['realtime', 'api-key.[REDACTED]'],
        });
        expect(handshake.protocols).toEqual(['realtime', 'api-key.given']);
    });

    test('a secret scheme stays a secret when it is spelled anew', () => {
        const handshake = new Handshake(new Secret('wss://example.com/'));
        expect(handshake.web().holdsSecret()).toBe(true);
        expect(handshake.web().expose()).toBe('https://example.com/');
        const moved = handshake.atWeb(new Secret('https://example.net/'));
        expect(moved.url.holdsSecret()).toBe(true);
        expect(moved.url.expose()).toBe('wss://example.net/');
        expect(() => new Handshake('wss://example.com/').atWeb(SecretText.empty())).toThrow(
            new NotASocket('scheme'),
        );
        expect(() => new Handshake('wss://example.com/').atWeb('https')).toThrow(NotASocket);
        expect(() => new Handshake('ws://u@x/').web()).toThrow(new NotASocket('user'));
        // A scheme cut between two pieces is read whole as a place, and spelled anew in none.
        const cut = new Handshake(new SecretText(['ws', '://example.com/']));
        expect(cut.place().host).toBe('example.com');
        expect(() => cut.web()).toThrow(new NotASocket('scheme'));
    });

    test('a bound secret is sent in a handshake to its host alone, and is not shown', () => {
        const token = (): Secret =>
            new Secret('tok-4f9a', 'GATEWAY_TOKEN').onlyTo(['gateway.example']);
        const to = (url: string): Handshake => new Handshake(url).header('authorization', token());
        const here = to('wss://Gateway.Example.:8443/?v=10');
        expect(here.misdirected()).toBeUndefined();
        expect(here.unsendable()).toBeUndefined();

        const refused = to('wss://gateway.evil.example/?v=10').misdirected();
        expect([refused?.kind, refused?.secretName, refused?.host]).toEqual([
            'unlisted',
            'GATEWAY_TOKEN',
            'gateway.evil.example',
        ]);
        expect(to('wss://gateway.evil.example/?v=10').unsendable()).toBe(refused?.toString());
        expect(`${String(refused)} ${inspect(refused)}`).not.toContain('tok-4f9a');

        // A `ws:` socket is plain, whatever the handshake allows.
        const plain = to('ws://gateway.example/').cleartextAllowed();
        expect(plain.misdirected()?.kind).toBe('plain');
        expect(plain.unsendable()).toBe(plain.misdirected()?.toString());
        // What cannot be written at all is said first, and a secret bound to nothing is held to
        // nothing.
        expect(to('wss://gateway.evil.example/').protocol('a b').unsendable()).toBe(
            'its sub-protocols cannot be sent',
        );
        const free = new Handshake('wss://other.example/').header('authorization', new Secret('t'));
        expect(free.misdirected()).toBeUndefined();
    });

    test("a bound secret in a handshake's URL is held to its hosts, spelled anew or not", () => {
        const url = (text: string): Secret =>
            new Secret(text, 'GATEWAY_URL').onlyTo(['gateway.example']);
        expect(
            new Handshake(url('wss://gateway.example/?ticket=tk')).misdirected(),
        ).toBeUndefined();
        const refused = new Handshake(url('wss://other.example/?ticket=tk')).misdirected();
        expect([refused?.secretName, refused?.host]).toEqual(['GATEWAY_URL', 'other.example']);
        // The web URL and the socket's URL spelled from one are bound as the secret is.
        const web = new Handshake(url('wss://gateway.example/?ticket=tk')).web();
        expect(web.carried().map((carried) => carried.name)).toEqual(['GATEWAY_URL']);
        const moved = new Handshake('wss://gateway.example/').atWeb(url('https://other.example/'));
        expect(moved.misdirected()?.host).toBe('other.example');
        // A URL no socket is opened to is judged as it is written.
        expect(new Handshake(url('gopher://gateway.example/')).misdirected()?.kind).toBe(
            'hostless',
        );
        expect(new Handshake(url('https://other.example/')).misdirected()?.host).toBe(
            'other.example',
        );
    });

    test('a dial says whether a bound secret may be written over it', () => {
        const password = new Secret('hunter2', 'SMTP_PASSWORD').onlyTo(['smtp.example.org']);
        const dial = Dial.plain('smtp.example.org', 587);
        expect(dial.misdirected(password, true)).toBeUndefined();
        expect(dial.misdirected(password, false)?.kind).toBe('plain');
        expect(dial.cleartextAllowed().misdirected(password, false)?.kind).toBe('plain');
        const elsewhere = Dial.tls('smtp.evil.example', 465).misdirected(password, true);
        expect([elsewhere?.kind, elsewhere?.secretName, elsewhere?.host]).toEqual([
            'unlisted',
            'SMTP_PASSWORD',
            'smtp.evil.example',
        ]);
        expect(
            Dial.tls('smtp.evil.example', 465).misdirected(new Secret('free'), false),
        ).toBeUndefined();
    });

    test('a dial is held to the hosts of each secret it writes, and shows none', () => {
        const password = new Secret('hunter2', 'SMTP_PASSWORD').onlyTo(['smtp.example.org']);
        const there = Dial.tls('smtp.evil.example', 465).writing(new Secret('free'));
        expect(there.misdirects()).toBeUndefined();
        const writing = there.writing(password);
        expect(writing.misdirects()?.secretName).toBe('SMTP_PASSWORD');
        expect(inspect(writing) + JSON.stringify(writing)).not.toContain('hunter2');
        const here = Dial.plain('smtp.example.org', 587).writing(password);
        expect(here.misdirects()).toBeUndefined();
        expect(here.cleartextAllowed().misdirects()?.kind).toBe('plain');
    });

    test('the first header refused is the one it says', () => {
        const handshake = new Handshake('wss://example.com/').header('A B', 'x').header('C', 'y\n');
        expect(handshake.unsendable()).toBe(
            "a header cannot be sent: a header's name is a token of RFC 9110, at byte 1",
        );
        expect(handshake.headers).toEqual([]);
    });

    test("says why a URL is no socket's, in the words of every language", () => {
        const refused = (url: string): unknown => {
            try {
                return new Handshake(url).place();
            } catch (error) {
                return error;
            }
        };
        expect(refused('wss://u@example.com/')).toMatchObject({
            name: 'NotASocket',
            kind: 'user',
            message: 'it names a user, and a credential goes in a header',
        });
        expect(refused('wss://[::1/')).toMatchObject({
            kind: 'host',
            message: 'its host cannot be read',
        });
        for (const url of [
            'http://example.com/',
            'ws:example.com',
            'wss:/example.com/',
            'example.com',
        ]) {
            expect(refused(url)).toMatchObject({
                kind: 'scheme',
                message: 'it is no ws: or wss: URL',
            });
        }
        expect(refused('wss://example.com:x/')).toMatchObject({
            kind: 'port',
            message: 'its port cannot be read',
        });
        expect(refused('wss://example.com/a b')).toMatchObject({
            kind: 'target',
            message: 'its path or query cannot be sent as it is written',
        });
        const place = new Handshake('WSS://example.com#top').place();
        expect([place.secured, place.authority, place.target()]).toEqual([
            true,
            'example.com',
            '/',
        ]);
        expect(new Handshake('Ws://example.com/a?b#c').place().secured).toBe(false);
        expect(new Handshake('ws://example.com/a?b#c').place().target()).toBe('/a?b');
    });

    test('takes one sub-protocol chosen of those offered, and no more', () => {
        const handshake = new Handshake('wss://example.com/').protocol('a').protocol('b');
        expect(handshake.unchosen(['b'])).toBeUndefined();
        expect(handshake.unchosen(['a', 'b'])).toBe('it chose a sub-protocol that was not offered');
    });
});

describe('a dial', () => {
    test('says why where it cannot be made', () => {
        expect(() => Dial.tls('example.com', 65_536)).toThrow(
            new RangeError('a port is a whole number from 0 to 65535'),
        );
        expect(() => Dial.tls('example.com', 1.5)).toThrow(RangeError);
        expect(() => Dial.tls('example.com', -1)).toThrow(RangeError);
        expect(() => Dial.plain('example.com', 0)).toThrow(new NotADial('port'));
        let thrown: unknown;
        try {
            Dial.plain('127.1', 25);
        } catch (error) {
            thrown = error;
        }
        expect(thrown).toMatchObject({
            name: 'NotADial',
            kind: 'host',
            message:
                'the host is neither an address nor a host name: the host name ends in a number, which is read as an address, at byte 4',
        });
    });

    test('says a port of 0, and a host half in brackets, in its own words', () => {
        expect(() => Dial.plain('example.com', 0)).toThrow(
            'port 0 is no port a connection is made to',
        );
        for (const host of ['[::1', 'x::1]']) {
            expect(() => Dial.tls(host, 25)).toThrow(NotADial);
        }
    });

    test('may allow cleartext, and keeps the rest', () => {
        const dial = Dial.plain('[::1]', 25);
        expect(dial.allowsCleartext).toBe(false);
        const open = dial.cleartextAllowed();
        expect([open.allowsCleartext, open.host, open.port, open.opensSecured]).toEqual([
            true,
            '::1',
            25,
            false,
        ]);
        expect(open.address?.toString()).toBe('::1');
        expect(open.place()).toBe('[::1]:25');
    });
});
