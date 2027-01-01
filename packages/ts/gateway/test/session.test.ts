import { inspect } from 'node:util';

import { Backoff } from '@nightworksio/lunarlight-backoff';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import * as discordProtocol from '../src/discord/protocol.ts';
import { Sent } from '../src/discord/sent.ts';
import { GatewayError, Limits, discord, slack } from '../src/index.ts';
import * as slackProtocol from '../src/slack/protocol.ts';

const at = (milliseconds: number) => new Date(milliseconds);

test('every bound, address, opcode and close code of a platform is the Rust crate’s', () => {
    // The Rust crate writes the constants of each platform under its name, and a wait in
    // milliseconds, as a wait is counted here. A set is compared as the list Rust writes.
    for (const [platform, ...modules] of [
        ['discord', discord, discordProtocol],
        ['slack', slack, slackProtocol],
    ] as const) {
        const rust = tables('gateway')[platform] as Readonly<Record<string, unknown>>;
        const named = Object.fromEntries(
            modules
                .flatMap((module) => Object.entries(module))
                .filter(([name]) => /^[A-Z_]+$/.test(name))
                .map(([name, value]) => [name, value instanceof Set ? [...value] : value]),
        );
        expect(named, platform).toEqual(rust);
    }
});

/** A source of random bytes that has none to give. */
const none = () => {
    throw new Error('no bytes');
};

/** A source that gives `drawn` every time. */
const always = (drawn: number) => (into: Uint8Array) => {
    into.set([drawn >> 8, drawn & 0xff]);
};

/** The kind of the error `call` throws. */
function kindOf(call: () => unknown): string {
    try {
        call();
    } catch (error) {
        if (error instanceof GatewayError) {
            return error.kind;
        }
        throw error;
    }
    return 'none';
}

const identify = new discord.Identify(513).properties('linux', 'bot', 'bot');

/** A Discord session connected, greeted and taken up, whose draws are each `drawn` or none. */
function held(random: (into: Uint8Array) => void = none, settings = new discord.Settings()) {
    const session = new discord.Session(Secret.of('bot.token-1'), identify, settings, random);
    session.start(at(0));
    session.received(at(0), '{"op":10,"d":{"heartbeat_interval":41250}}');
    session.received(
        at(10),
        '{"op":0,"s":1,"t":"READY","d":{"session_id":"session","resume_gateway_url":"wss://resume.discord.gg/"}}',
    );
    return session;
}

describe('a Discord session', () => {
    test('names itself as the caller says, in a shard where one is named', () => {
        const named = new discord.Identify(1);
        expect(named.intents()).toBe(1);
        expect(named.shard(1, 1)).toBeUndefined();
        expect(named.shard(-1, 2)).toBeUndefined();
        expect(named.shard(0, 2 ** 32)).toBeUndefined();
        expect(named.shard(0.5, 2)).toBeUndefined();
        expect(() => new discord.Identify(-1)).toThrow('the intents is a count, not -1');
        const session = new discord.Session(
            Secret.of('t'),
            named.shard(0, 2) ?? named,
            undefined,
            none,
        );
        session.start(at(0));
        const [greeted] = session.received(at(0), '{"op":10,"d":{}}');
        expect(greeted?.act === 'send' && JSON.parse(greeted.frame.expose())).toEqual({
            op: 2,
            d: {
                token: 't',
                intents: 1,
                properties: { os: '', browser: 'lunarlight', device: 'lunarlight' },
                shard: [0, 2],
            },
        });
        expect(greeted?.act === 'send' && greeted.frame.toString()).toContain('"token":[REDACTED]');
    });

    test('writes a bound token into its frame bound to the same hosts', () => {
        const token = Secret.named('BOT', 'tok').onlyTo(['gateway.discord.gg']);
        const session = new discord.Session(token, identify, undefined, none);
        session.start(at(0));
        const [greeted] = session.received(at(0), '{"op":10,"d":{}}');
        const frame = greeted?.act === 'send' ? greeted.frame : undefined;
        expect(frame?.bound()?.hosts().map(String)).toEqual(['gateway.discord.gg']);
    });

    test('keeps a named token named where it redacts it', () => {
        const session = new discord.Session(Secret.named('BOT', 'tok'), identify, undefined, none);
        session.start(at(0));
        const [greeted] = session.received(at(0), '{"op":10}');
        expect(greeted?.act === 'send' && greeted.frame.toString()).toContain('[REDACTED:BOT]');
        expect(session.deadline()).toEqual(at(41_250));
    });

    test('is set up within what Rust holds', () => {
        const settings = new discord.Settings();
        expect(() => settings.helloWithin(-1)).toThrow('the wait for a greeting is a count');
        expect(() => settings.domains(['a..b'])).toThrow('"a..b" is not a host name');
        expect(kindOf(() => settings.gateway('https://gateway.discord.gg'))).toBe('bad_url');
        const proxied = settings.gateway('wss://proxy.example').gateway('wss://other.example/?v=9');
        const session = new discord.Session(Secret.of('t'), identify, proxied, none);
        expect(session.url()).toBe('wss://other.example/?v=9');
        expect(
            new discord.Session(
                Secret.of('t'),
                identify,
                settings.gateway('wss://proxy.example'),
            ).url(),
        ).toBe('wss://proxy.example/?v=10&encoding=json');
    });

    test('refuses what Rust types rule out', () => {
        const session = held();
        expect(() => session.closed(at(20), 70_000)).toThrow(
            'a close code is a number from 0 to 65535',
        );
        expect(() => session.closed(at(20), 1.5)).toThrow(RangeError);
        expect(() => session.send(at(20), 256, '{}')).toThrow(
            'an opcode is a number from 0 to 255',
        );
        expect(() => session.send(at(20), -1, '{}')).toThrow(RangeError);
        expect(() => session.start(at(Number.NaN))).toThrow('the time is not a valid date');
    });

    test('hands over what resumes it, its session id redacted', () => {
        const session = held();
        const resumable = session.resumable();
        expect(resumable?.sessionId().expose()).toBe('session');
        expect(session.sessionId()?.expose()).toBe('session');
        expect(session.sequence()).toBe(1);
        expect(resumable?.url()).toBe('wss://resume.discord.gg/');
        const shown =
            'Resumable { id: [REDACTED], sequence: 1, url: Some("wss://resume.discord.gg/") }';
        expect(String(resumable)).toBe(shown);
        expect(inspect(resumable)).toBe(shown);
        expect(JSON.stringify(resumable)).toBe(
            '{"sessionId":"[REDACTED]","sequence":1,"url":"wss://resume.discord.gg/"}',
        );
        expect(
            String(new discord.Resumable(Secret.of('s'), 3, 'wss://resume.discord.gg/?x=\\y')),
        ).toBe(
            'Resumable { id: [REDACTED], sequence: 3, url: Some("wss://resume.discord.gg/?[REDACTED]") }',
        );
        const bare = new discord.Resumable(Secret.of('s'), 2);
        expect([bare.url(), JSON.stringify(bare), String(bare)]).toEqual([
            undefined,
            '{"sessionId":"[REDACTED]","sequence":2,"url":null}',
            'Resumable { id: [REDACTED], sequence: 2, url: None }',
        ]);
        expect(kindOf(() => new discord.Resumable(Secret.of('s'), 2, 'https://a.example'))).toBe(
            'bad_url',
        );
        expect(() => new discord.Resumable(Secret.of('s'), -2)).toThrow('the sequence is a count');
    });

    test('takes up a session another left, but not at an address outside its domains', () => {
        const left = new discord.Resumable(Secret.of('s'), 7, 'wss://evil.example/');
        const session = discord.Session.resumeFrom(
            Secret.of('t'),
            identify,
            new discord.Settings(),
            none,
            left,
        );
        expect(session.start(at(0))).toEqual([{ act: 'connect', url: discord.GATEWAY }]);
        expect(session.start(at(1))).toEqual([]);
        const [resumed] = session.received(at(0), '{"op":10}');
        expect(resumed?.act === 'send' && JSON.parse(resumed.frame.expose())).toEqual({
            op: 6,
            d: { token: 't', session_id: 's', seq: 7 },
        });
    });

    test('shows an event by its length', () => {
        const session = held();
        const [event] = session.received(at(20), '{"op":0,"t":"MESSAGE_CREATE","d":{"token":"é"}}');
        if (event?.act !== 'dispatch') {
            throw new Error('no dispatch');
        }
        const { dispatch } = event;
        expect([dispatch.name(), dispatch.sequence(), dispatch.data()]).toEqual([
            'MESSAGE_CREATE',
            undefined,
            '{"token":"é"}',
        ]);
        const shown = 'Dispatch { name: "MESSAGE_CREATE", sequence: None, data: 14 bytes }';
        expect([String(dispatch), inspect(dispatch), JSON.stringify(dispatch)]).toEqual([
            shown,
            shown,
            '{"name":"MESSAGE_CREATE","sequence":null,"data":"14 bytes"}',
        ]);
        expect(String(new discord.Dispatch('A"\u0001\u00e9', 5, 'null'))).toBe(
            'Dispatch { name: "A\\"\\u{1}é", sequence: Some(5), data: 4 bytes }',
        );
        const one = new discord.Dispatch('X', undefined, '0');
        expect([String(one), JSON.stringify(one)]).toEqual([
            'Dispatch { name: "X", sequence: None, data: 1 byte }',
            '{"name":"X","sequence":null,"data":"1 byte"}',
        ]);
        const [ready] = held().received(at(20), '{"op":0,"s":5,"t":"READY"}');
        expect(ready?.act === 'dispatch' && JSON.stringify(ready.dispatch)).toBe(
            '{"name":"READY","sequence":5,"data":"4 bytes"}',
        );
    });

    test('hands over a number too large for a float as it was written', () => {
        const large = '-99999999999999999999.5E899999999999';
        const [event] = held().received(at(20), `{"op":0,"s":6,"t":"","d":${large}}`);
        expect(event?.act === 'dispatch' && event.dispatch.data()).toBe(large);
    });

    test('does not follow a resume address that is not a wss URL', () => {
        const session = held();
        session.received(
            at(20),
            '{"op":0,"t":"READY","d":{"session_id":"x","resume_gateway_url":"https://discord.gg"}}',
        );
        expect(session.resumable()?.url()).toBeUndefined();
        session.received(at(20), '{"op":0,"t":"READY","d":{"session_id":1}}');
        expect(session.resumable()).toBeUndefined();
    });

    test('reads what comes while greeting, and a frame without its opcode is malformed', () => {
        const session = new discord.Session(Secret.of('t'), identify, undefined, none);
        expect(session.deadline()).toBeUndefined();
        session.start(at(0));
        expect(session.received(at(1), '{"op":11}')).toEqual([]);
        expect(kindOf(() => session.received(at(1), '{"d":1}'))).toBe('malformed');
        expect(kindOf(() => session.received(at(1), '{"op":null}'))).toBe('malformed');
        expect(session.tick(at(2))).toEqual([]);
        expect(kindOf(() => session.send(at(2), 3, '{}'))).toBe('not_ready');
        expect(session.received(at(3), '{"op":9,"d":true}')).toEqual([
            { act: 'close', code: 1000 },
            { act: 'lost', cause: { kind: 'invalid' }, wait: 5000 },
        ]);
        // A refused session waits five seconds where there is no draw to spread it.
        expect(session.deadline()).toEqual(at(5003));
        expect(session.closed(at(4), 4004)).toEqual([]);
        expect(session.stop()).toEqual([]);
        expect(session.suspend()).toEqual([]);
        expect(session.deadline()).toBeUndefined();
    });

    test('hands on an event that comes before the greeting, and refuses one that names no type', () => {
        const early = new discord.Session(Secret.of('t'), identify, undefined, none);
        early.start(at(0));
        const [ready] = early.received(at(1), '{"op":0,"s":1,"t":"READY","d":{}}');
        expect(ready?.act === 'dispatch' && ready.dispatch.name()).toBe('READY');
        expect(kindOf(() => early.send(at(2), 3, '{}'))).toBe('not_ready');
        expect(kindOf(() => held().received(at(20), '{"op":0,"s":2,"d":{}}'))).toBe('malformed');
    });

    test('refuses what the caller sends that is not JSON, too long, or past the rate limit', () => {
        const session = held(always(0));
        expect(kindOf(() => session.send(at(20), 3, '{'))).toBe('bad_payload');
        expect(kindOf(() => session.send(at(20), 3, `"${'x'.repeat(5000)}"`))).toBe('oversized');
        expect(kindOf(() => session.send(at(20), 3, `"${'x'.repeat(4090)}"`))).toBe('oversized');
        expect(kindOf(() => session.send(at(20), 3, '[[[]]]'))).toBe('none');
        const shallow = held(
            always(0),
            new discord.Settings().limits(new Limits().bytes(1000).depth(2)),
        );
        expect(kindOf(() => shallow.send(at(20), 3, '[[[]]]'))).toBe('bad_payload');
        let sent = 0;
        let refusal: GatewayError | undefined;
        while (refusal === undefined) {
            try {
                session.send(at(30), 3, ' {} ');
                sent++;
            } catch (error) {
                refusal = error as GatewayError;
            }
        }
        // Two frames went before, and a window of 41.25 seconds' beats holds back three more; one
        // more may go once the identification, sent at the start, leaves the window.
        expect(sent).toBe(120 - 2 - 3);
        expect([refusal.kind, refusal.retryAfter]).toEqual(['limited', 59_970]);
        expect(kindOf(() => session.send(at(59_999), 3, '{}'))).toBe('limited');
        expect(session.send(at(60_010), 3, '{}')).toHaveLength(1);
    });

    test('keeps no more frames than the window holds', () => {
        const session = held();
        for (let beat = 0; beat < 130; beat++) {
            session.received(at(20), '{"op":1}');
        }
        expect(kindOf(() => session.send(at(20), 3, '{}'))).toBe('limited');
    });

    test("ends on Discord's side when stopped, and is kept there when suspended", () => {
        const stopped = held();
        expect(stopped.stop()).toEqual([{ act: 'close', code: 1000 }]);
        expect(stopped.resumable()).toBeUndefined();
        const suspended = held();
        expect(suspended.suspend()).toEqual([{ act: 'close', code: 4200 }]);
        expect(suspended.resumable()?.sequence()).toBe(1);
        expect(suspended.received(at(30), '{"op":11}')).toEqual([]);
    });

    test('stops on a close code reconnecting cannot help', () => {
        const session = held();
        const [stop] = session.closed(at(20), 4014);
        expect(stop?.act === 'stop' && [stop.error.kind, stop.error.closeCode]).toEqual([
            'closed',
            4014,
        ]);
    });

    test('waits as its backoff says', () => {
        const settings = new discord.Settings().backoff(new Backoff(10, 20)).helloWithin(5);
        const session = held(none, settings);
        session.closed(at(100), undefined);
        expect(session.deadline()).toEqual(at(110));
        session.tick(at(110));
        expect(session.deadline()).toEqual(at(115));
        session.tick(at(115));
        expect(session.deadline()).toEqual(at(135));
    });
});

/** A Slack session with its first connection opened, whose draws are none. */
function opened(settings = new slack.Settings()) {
    const session = new slack.Session(Secret.of('xapp-1'), settings, none);
    session.start();
    session.answered(at(0), {
        status: 200,
        headers: [],
        body: '{"ok":true,"url":"wss://a.slack.com/link?ticket=t"}',
    });
    return session;
}

describe('a session', () => {
    test('refuses an app-level token a header cannot carry as it is when it is made', () => {
        for (const given of ['', 'xapp\n', 'xapp\r\nX-Other: 1', ' xapp', 'xapp ', 'x\u00f6pp']) {
            expect(kindOf(() => new slack.Session(Secret.of(given), undefined, none))).toBe(
                'bad_token',
            );
        }
    });

    test('shows where it is and never its token or its id', () => {
        const fresh = new discord.Session(Secret.named('BOT', 'bot.token-1'), identify);
        expect([JSON.stringify(fresh), inspect(fresh)]).toEqual([
            '{"token":"[REDACTED:BOT]","state":"idle","sequence":null,"sessionId":"none"}',
            "Session {\n  token: '[REDACTED:BOT]',\n  state: 'idle',\n  sequence: null,\n  sessionId: 'none'\n}",
        ]);
        const open = held();
        expect(open.toJSON()).toEqual({
            token: '[REDACTED]',
            state: 'open',
            sequence: 1,
            sessionId: '[REDACTED]',
        });
        const plain = new slack.Session(Secret.of('xapp-1'), undefined, none);
        expect(JSON.stringify(plain)).toBe(
            '{"token":"[REDACTED]","state":"idle","live":null,"fresh":null}',
        );
        plain.start();
        plain.answered(at(0), {
            status: 200,
            headers: [],
            body: '{"ok":true,"url":"wss://a.slack.com/link"}',
        });
        expect(inspect(plain)).toBe(
            "Session { token: '[REDACTED]', state: 'settled', live: 1, fresh: null }",
        );
        for (const session of [fresh, open, plain]) {
            for (const shown of [
                JSON.stringify(session),
                inspect(session, { showHidden: true, depth: 9 }),
            ]) {
                expect(shown).not.toContain('token-1');
                expect(shown).not.toContain('xapp-1');
                expect(shown).not.toContain('"session"');
            }
        }
    });
});

describe('a Slack session', () => {
    test('asks for a connection with its token as a bearer', () => {
        const session = new slack.Session(
            Secret.of('xapp-1'),
            new slack.Settings().api('https://proxy.example/api'),
        );
        const request = session.opening();
        expect([request.method, request.url.expose(), request.mostBytes]).toEqual([
            'POST',
            'https://proxy.example/api/apps.connections.open',
            65_536,
        ]);
        expect(request.headers.map(([name, value]) => [name, String(value)])).toEqual([
            ['Content-Type', 'application/x-www-form-urlencoded'],
            ['Authorization', 'Bearer [REDACTED]'],
        ]);
        expect(
            new slack.Session(Secret.of('x'), new slack.Settings().api('https://p.example/'))
                .opening()
                .url.expose(),
        ).toBe('https://p.example/apps.connections.open');
    });

    test('says why it waits, with the close code a connection ended with', () => {
        const session = new slack.Session(Secret.of('x'), undefined, none);
        session.start();
        session.answered(at(0), {
            status: 200,
            headers: [],
            body: '{"ok":true,"url":"wss://a.slack.com/link"}',
        });
        for (const code of [65_536, -1, 1.5]) {
            expect(() => session.closed(at(1), 1, code)).toThrow(
                new RangeError(`a close code is a number from 0 to 65535, not ${code}`),
            );
        }
        expect(session.closed(at(1), 1, 1011)).toEqual([
            { act: 'lost', link: 1, cause: { kind: 'closed', code: 1011 }, wait: 1000 },
        ]);
        expect(session.closed(at(2), 1)).toEqual([]);
        for (const code of [0, 0xffff]) {
            expect(session.closed(at(2), 1, code)).toEqual([]);
        }
    });

    test('asks for a connection naming the agent the settings name', () => {
        const named = new slack.Session(
            Secret.of('xapp-1'),
            new slack.Settings().agent('acme-bot/1.2'),
        ).opening();
        expect(named.headers.map(([name, value]) => [name, String(value)])).toEqual([
            ['Content-Type', 'application/x-www-form-urlencoded'],
            ['User-Agent', 'acme-bot/1.2'],
            ['Authorization', 'Bearer [REDACTED]'],
        ]);
        for (const refused of ['', 'a\r\nX-Injected: yes', 'b\u00f6t', 'bot ', ' bot', '\u0000']) {
            expect(kindOf(() => new slack.Settings().agent(refused))).toBe('bad_agent');
        }
        expect(() => new slack.Settings().agent('a\tb')).not.toThrow();
    });

    test('is set up within what Rust holds', () => {
        const settings = new slack.Settings();
        expect(() => settings.helloWithin(1.5)).toThrow('the wait for a greeting is a count');
        expect(() => settings.renewBefore(-1)).toThrow(
            'the margin before a connection ends is a count',
        );
        expect(() => settings.lastsAtMost(0.5)).toThrow(
            'the longest a connection is held is a count',
        );
        expect(() => settings.domains(['10.1'])).toThrow('"10.1" is not a host name');
    });

    test('keeps the ticket of an address a secret', () => {
        const session = new slack.Session(Secret.of('xapp-1'), undefined, none);
        session.start();
        const [effect] = session.answered(at(0), {
            status: 200,
            headers: [],
            body: new TextEncoder().encode('{"ok":true,"url":"wss://a.slack.com/link?ticket=t"}'),
        });
        expect(
            effect?.act === 'connect' && [
                effect.link,
                String(effect.address),
                effect.address.expose(),
            ],
        ).toEqual([1, 'wss://a.slack.com/link?[REDACTED]', 'wss://a.slack.com/link?ticket=t']);
        const plain = new slack.Session(Secret.of('xapp-1'), undefined, none);
        plain.start();
        const [bare] = plain.answered(at(0), {
            status: 200,
            headers: [],
            body: '{"ok":true,"url":"wss://a.slack.com/link"}',
        });
        expect(bare?.act === 'connect' && String(bare.address)).toBe('wss://a.slack.com/link');
    });

    test('asks again for an answer it cannot read', () => {
        const again = (
            answer: slack.Effect[] extends never ? never : Parameters<slack.Session['answered']>[1],
        ) => {
            const session = new slack.Session(Secret.of('x'), undefined, none);
            session.start();
            const effects = session.answered(at(0), answer);
            return [effects, session.deadline()?.getTime()];
        };
        const unaddressed = (status: number, answered?: string): slack.Effect[] => [
            {
                act: 'lost',
                link: undefined,
                cause:
                    answered === undefined
                        ? { kind: 'unaddressed', status }
                        : { kind: 'unaddressed', status, answered },
                wait: 1000,
            },
        ];
        for (const [answer, lost] of [
            ...(['unconnected', 'broken', 'timed_out'] as const).map(
                (unanswered) =>
                    [
                        unanswered,
                        [
                            {
                                act: 'lost',
                                link: undefined,
                                cause: { kind: 'unanswered', unanswered },
                                wait: 1000,
                            },
                        ],
                    ] as const,
            ),
            [{ status: 500, headers: [], body: '' }, unaddressed(500)],
            [{ status: 199, headers: [], body: '' }, unaddressed(199)],
            [{ status: 429, headers: [], body: '' }, unaddressed(429)],
            [{ status: 200, headers: [], body: null }, unaddressed(200)],
            [{ status: 200, headers: [], body: new Uint8Array([0xff]) }, unaddressed(200)],
            [{ status: 200, headers: [], body: '{' }, unaddressed(200)],
            [{ status: 200, headers: [], body: '{"ok":true}' }, unaddressed(200)],
            [{ status: 200, headers: [], body: '{"ok":true,"url":1}' }, unaddressed(200)],
            [
                { status: 200, headers: [], body: '{"ok":true,"url":"https://a.slack.com/"}' },
                unaddressed(200),
            ],
            [{ status: 200, headers: [], body: '{"ok":1}' }, unaddressed(200)],
            [
                { status: 200, headers: [], body: '{"ok":false,"error":"Invalid_Auth"}' },
                unaddressed(200),
            ],
            [
                { status: 200, headers: [], body: '{"ok":false,"error":"fatal_error"}' },
                unaddressed(200, 'fatal_error'),
            ],
            [
                { status: 200, headers: [], body: '{"ok":false,"error":"fatal_error: token"}' },
                unaddressed(200),
            ],
            [{ status: 200, headers: [], body: '{"ok":false,"error":2}' }, unaddressed(200)],
            [
                { status: 200, headers: [], body: `{"ok":false,"error":"${'a'.repeat(65)}"}` },
                unaddressed(200),
            ],
            [
                { status: 200, headers: [], body: `{"ok":false,"error":"${'a'.repeat(64)}"}` },
                unaddressed(200, 'a'.repeat(64)),
            ],
            [
                { status: 200, headers: [], body: '{"ok":false,"error":"ratelimited"}' },
                unaddressed(200, 'ratelimited'),
            ],
        ] as const) {
            expect([answer, again(answer)]).toEqual([answer, [lost, 1000]]);
        }
        const [effects] = again({ status: 403, headers: [], body: '' });
        expect(
            Array.isArray(effects) &&
                effects[0]?.act === 'stop' && [effects[0].error.kind, effects[0].error.status],
        ).toEqual(['refused', 403]);
        expect(
            again({
                status: 200,
                headers: [['Retry-After', '5']],
                body: '{"ok":false,"error":"ratelimited"}',
            })[1],
        ).toBe(5000);
    });

    test('changes nothing for what comes over no connection it holds, or when it asked for none', () => {
        const session = opened();
        expect(session.answered(at(1), { status: 200, headers: [], body: '' })).toEqual([]);
        expect(session.received(at(1), 9, '{')).toEqual([]);
        expect(session.received(at(1), 1, '{"type":"events_api"}')).toEqual([]);
        expect(session.received(at(1), 1, '{"envelope_id":"e"}')).toEqual([]);
        expect(kindOf(() => session.received(at(1), 1, '{"type":1}'))).toBe('malformed');
        expect(session.closed(at(1), 9)).toEqual([]);
        expect(session.start()).toEqual([]);
        expect(session.deadline()).toEqual(at(10_000));
    });

    test('shows an envelope by its length', () => {
        const session = opened();
        const [delivered] = session.received(
            at(5),
            1,
            '{"type":"events_api","envelope_id":"e-1","payload":{"a":"é"},"retry_attempt":2,"retry_reason":"timeout","accepts_response_payload":true}',
        );
        if (delivered?.act !== 'envelope') {
            throw new Error('no envelope');
        }
        const { envelope } = delivered;
        expect([
            envelope.id(),
            envelope.kind(),
            envelope.payload(),
            envelope.acceptsResponsePayload(),
            envelope.retryAttempt(),
            envelope.retryReason(),
        ]).toEqual(['e-1', 'events_api', '{"a":"é"}', true, 2, 'timeout']);
        const shown =
            'Envelope { id: "e-1", kind: "events_api", payload: 10 bytes, accepts_response_payload: true, retry_attempt: 2, retry_reason: Some("timeout") }';
        expect([String(envelope), inspect(envelope)]).toEqual([shown, shown]);
        expect(JSON.stringify(envelope)).toBe(
            '{"id":"e-1","kind":"events_api","payload":"10 bytes","acceptsResponsePayload":true,"retryAttempt":2,"retryReason":"timeout"}',
        );
        const [plain] = session.received(
            at(5),
            1,
            '{"type":"x","envelope_id":"e-2","retry_reason":""}',
        );
        expect(plain?.act === 'envelope' && JSON.stringify(plain.envelope)).toBe(
            '{"id":"e-2","kind":"x","payload":"4 bytes","acceptsResponsePayload":false,"retryAttempt":0,"retryReason":null}',
        );
        expect(plain?.act === 'envelope' && String(plain.envelope)).toBe(
            'Envelope { id: "e-2", kind: "x", payload: 4 bytes, accepts_response_payload: false, retry_attempt: 0, retry_reason: None }',
        );
        expect(String(new slack.Envelope('e\u0001', 'k\u200b', '', false, 0, 'r\u00a0'))).toBe(
            'Envelope { id: "e\\u{1}", kind: "k\\u{200b}", payload: 0 bytes, accepts_response_payload: false, retry_attempt: 0, retry_reason: Some("r\\u{a0}") }',
        );
        const one = new slack.Envelope('e', 'k', '0', false, 0, undefined);
        expect(String(one)).toContain('payload: 1 byte,');
        expect(JSON.stringify(one)).toContain('"payload":"1 byte"');
        expect(
            kindOf(() =>
                session.received(
                    at(5),
                    1,
                    '{"type":"x","envelope_id":"e","accepts_response_payload":1}',
                ),
            ),
        ).toBe('malformed');
    });

    test('refuses an acknowledgement that carries what is not JSON', () => {
        const session = opened();
        expect(kindOf(() => session.acknowledge('e', '{'))).toBe('bad_payload');
        expect(kindOf(() => session.acknowledge('e', `"${'x'.repeat(70_000)}"`))).toBe(
            'bad_payload',
        );
        const shallow = opened(new slack.Settings().limits(new Limits().bytes(100).depth(1)));
        expect(kindOf(() => shallow.acknowledge('e', '[[]]'))).toBe('bad_payload');
        const [sent] = session.acknowledge('e', ' {"text":"hi"} ');
        expect(sent?.act === 'send' && sent.frame.expose()).toBe(
            '{"envelope_id":"e","payload":{"text":"hi"}}',
        );
    });

    test('renews a connection when Slack says it ends, and within the hour whatever it says', () => {
        const session = opened();
        session.received(
            at(10),
            1,
            '{"type":"hello","debug_info":{"approximate_connection_time":599}}',
        );
        expect(session.deadline()).toEqual(at(3_300_010));
        session.received(
            at(10),
            1,
            '{"type":"hello","debug_info":{"approximate_connection_time":"600"}}',
        );
        expect(session.deadline()).toEqual(at(3_300_010));
        session.received(
            at(10),
            1,
            '{"type":"hello","debug_info":{"approximate_connection_time":600}}',
        );
        expect(session.deadline()).toEqual(at(300_010));
        const near = opened(new slack.Settings().renewBefore(60_000));
        near.received(
            at(10),
            1,
            '{"type":"hello","debug_info":{"approximate_connection_time":3600}}',
        );
        expect(near.deadline()).toEqual(at(3_540_010));
    });

    test('closes both connections when it stops, and stays stopped', () => {
        const session = opened();
        session.received(
            at(10),
            1,
            '{"type":"hello","debug_info":{"approximate_connection_time":600}}',
        );
        session.tick(at(300_010));
        session.answered(at(300_020), {
            status: 200,
            headers: [],
            body: '{"ok":true,"url":"wss://b.slack.com/"}',
        });
        expect(session.stop()).toEqual([
            { act: 'close', link: 1, code: 1000 },
            { act: 'close', link: 2, code: 1000 },
        ]);
        expect(session.tick(at(400_000))).toEqual([]);
        expect(session.deadline()).toBeUndefined();
        expect(kindOf(() => session.acknowledge('e'))).toBe('not_ready');
    });
});

describe('a Discord session at each bound', () => {
    /** What `call` threw, which is a `GatewayError`. */
    function refusal(call: () => unknown): GatewayError {
        try {
            call();
        } catch (error) {
            if (error instanceof GatewayError) {
                return error;
            }
            throw error;
        }
        throw new Error('nothing was thrown');
    }

    /** The opcode of each frame `effects` send. */
    const opsOf = (effects: discord.Effect[]) =>
        effects.map((effect) =>
            effect.act === 'send'
                ? (JSON.parse(effect.frame.expose()) as { op: number }).op
                : effect.act,
        );

    /** A session greeted, which has sent its identification and has seen nothing more. */
    function greeted() {
        const session = new discord.Session(Secret.of('t'), identify, undefined, none);
        session.start(at(0));
        session.received(at(0), '{"op":10,"d":{"heartbeat_interval":41250}}');
        return session;
    }

    test('names every shard a count holds', () => {
        const most = 2 ** 32 - 1;
        expect(new discord.Identify(1).shard(most - 1, most)).toBeDefined();
        expect(new discord.Identify(1).shard(0, most)).toBeDefined();
    });

    test('takes every close code and opcode a number of their size holds', () => {
        for (const code of [0, 0xffff]) {
            expect(held().closed(at(20), code)).toEqual([
                { act: 'lost', cause: { kind: 'closed', code }, wait: 1000 },
            ]);
        }
        expect(() => held().closed(at(20), -1)).toThrow(
            new RangeError('a close code is a number from 0 to 65535, not -1'),
        );
        expect(held().send(at(20), 0, '{}')).toHaveLength(1);
        expect(held().send(at(20), 0xff, '{}')).toHaveLength(1);
    });

    test('names the byte a frame or a payload is wrong at', () => {
        const session = held();
        expect(refusal(() => session.received(at(20), '{"d":1}')).offset).toBe(0);
        expect(refusal(() => session.received(at(20), '{"op":0,"d":1}')).offset).toBe(0);
        expect(refusal(() => session.send(at(20), 3, '[1,]')).offset).toBe(3);
    });

    test('connects where it was told while a session is open, and resumes where Discord asks', () => {
        const session = held();
        expect(session.url()).toBe(discord.GATEWAY);
        expect(session.received(at(20), '{"op":7}')).toEqual([
            { act: 'close', code: 4200 },
            { act: 'lost', cause: { kind: 'asked' }, wait: 1000 },
        ]);
        const deadline = session.deadline() ?? at(0);
        expect(session.tick(deadline)).toEqual([
            { act: 'connect', url: 'wss://resume.discord.gg/?v=10&encoding=json' },
        ]);
        expect(opsOf(session.received(deadline, '{"op":10}'))).toEqual([6]);
    });

    test('resumes where Discord did not greet the connection in time', () => {
        const session = held();
        session.closed(at(20));
        session.tick(session.deadline() ?? at(0));
        const greeting = session.deadline() ?? at(0);
        expect(session.tick(greeting)).toEqual([
            { act: 'close', code: 4200 },
            { act: 'lost', cause: { kind: 'ungreeted' }, wait: 2000 },
        ]);
        const deadline = session.deadline() ?? at(0);
        session.tick(deadline);
        expect(opsOf(session.received(deadline, '{"op":10}'))).toEqual([6]);
    });

    test('identifies afresh where Discord gave no sequence to resume from, and forgets the session', () => {
        const session = greeted();
        session.received(at(10), '{"op":0,"t":"READY","d":{"session_id":"s"}}');
        expect(session.sessionId()?.expose()).toBe('s');
        session.closed(at(20));
        const deadline = session.deadline() ?? at(0);
        session.tick(deadline);
        expect(opsOf(session.received(deadline, '{"op":10}'))).toEqual([2]);
        expect(session.sessionId()).toBeUndefined();
    });

    test('does not resume at the address Discord named where it named no session', () => {
        const session = greeted();
        session.received(
            at(10),
            '{"op":0,"s":1,"t":"READY","d":{"resume_gateway_url":"wss://resume.discord.gg/"}}',
        );
        session.closed(at(20));
        expect(session.url()).toBe(discord.GATEWAY);
    });

    test('is ready to send once Discord takes it up again, and not for any other event', () => {
        const other = greeted();
        other.received(at(10), '{"op":0,"s":1,"t":"GUILD_CREATE","d":{}}');
        expect(kindOf(() => other.send(at(20), 3, '{}'))).toBe('not_ready');
        const resumed = discord.Session.resumeFrom(
            Secret.of('t'),
            identify,
            new discord.Settings(),
            none,
            new discord.Resumable(Secret.of('s'), 7),
        );
        resumed.start(at(0));
        resumed.received(at(0), '{"op":10}');
        expect(kindOf(() => resumed.send(at(5), 3, '{}'))).toBe('not_ready');
        resumed.received(at(10), '{"op":0,"s":8,"t":"RESUMED","d":{}}');
        expect(resumed.send(at(20), 3, '{}')).toHaveLength(1);
    });

    test('names the gateway it is told as it was written, with the query it names', () => {
        expect(
            new discord.Session(
                Secret.of('t'),
                identify,
                new discord.Settings().gateway('wss://proxy.example/?'),
            ).url(),
        ).toBe('wss://proxy.example/?');
    });

    test('waits for the frame whose leaving makes room for one more of the caller’s', () => {
        // The identification and two beats Discord asked for went at 0, 10 and 20, and the
        // caller filled the window but for the three frames held back for beats.
        const session = held();
        session.received(at(10), '{"op":1}');
        session.received(at(20), '{"op":1}');
        for (let sent = 0; sent < discord.MOST_SENT - 6; sent++) {
            session.send(at(30), 3, '{}');
        }
        expect(refusal(() => session.send(at(40), 3, '{}')).retryAfter).toBe(
            discord.RATE_WINDOW - 40,
        );
        // A beat more fills the window past the room held back, and room comes once the second
        // frame leaves.
        session.received(at(50), '{"op":1}');
        expect(refusal(() => session.send(at(60), 3, '{}')).retryAfter).toBe(
            discord.RATE_WINDOW + 10 - 60,
        );
    });
});

describe('the frames a Discord connection sent', () => {
    test('are no more than the limit, however many the session sends itself', () => {
        const sent = new Sent();
        for (let at = 0; at < discordProtocol.MOST_SENT + 5; at++) {
            sent.add(at);
        }
        expect(sent.size).toBe(discordProtocol.MOST_SENT);
    });

    test('leave room for one more until as many as the limit are counted with those held back', () => {
        const sent = new Sent();
        for (let at = 0; at < discordProtocol.MOST_SENT - 4; at++) {
            sent.add(at);
        }
        expect(sent.wait(200, 3)).toBeUndefined();
        sent.add(200);
        expect(sent.wait(200, 3)).toBe(discordProtocol.RATE_WINDOW - 200);
        expect(sent.wait(200, 4)).toBe(discordProtocol.RATE_WINDOW + 1 - 200);
    });

    test('are forgotten once the window has passed since each was sent', () => {
        const sent = new Sent();
        sent.add(0);
        expect(sent.wait(discordProtocol.RATE_WINDOW - 1, discordProtocol.MOST_SENT - 1)).toBe(1);
        expect(
            sent.wait(discordProtocol.RATE_WINDOW, discordProtocol.MOST_SENT - 1),
        ).toBeUndefined();
        expect(sent.size).toBe(0);
    });
});

describe('a Slack session at each bound', () => {
    const ok = '{"ok":true,"url":"wss://b.slack.com/"}';

    /** A session that asked for its first connection and was answered with `status` and `body`. */
    function answered(
        status: number,
        body: string,
        headers: [string, string][] = [],
        settings = new slack.Settings(),
    ) {
        const session = new slack.Session(Secret.of('x'), settings, none);
        session.start();
        const effects = session.answered(at(0), { status, headers, body });
        return { effects, deadline: session.deadline()?.getTime() };
    }

    test('connects only where Slack answered with a success', () => {
        for (const status of [199, 300]) {
            expect(answered(status, ok)).toEqual({
                effects: [
                    {
                        act: 'lost',
                        link: undefined,
                        cause: { kind: 'unaddressed', status },
                        wait: 1000,
                    },
                ],
                deadline: 1000,
            });
        }
        for (const status of [200, 299]) {
            expect(answered(status, ok).effects.map((effect) => effect.act)).toEqual(['connect']);
        }
    });

    test('waits as Slack asks only where it says it is rate limited', () => {
        const after: [string, string][] = [['Retry-After', '5']];
        expect(answered(200, '{"ok":false,"error":"fatal_error"}', after).deadline).toBe(1000);
        expect(answered(200, '{"ok":false,"error":"ratelimited"}', after).deadline).toBe(5000);
    });

    test('waits as its backoff says', () => {
        const settings = new slack.Settings().backoff(new Backoff(10, 20));
        expect(answered(500, '', [], settings).deadline).toBe(10);
    });

    test('names the byte an acknowledgement’s payload is wrong at', () => {
        let offset: number | undefined;
        try {
            opened().acknowledge('e', '[1,]');
        } catch (error) {
            offset = (error as GatewayError).offset;
        }
        expect(offset).toBe(3);
    });

    test('renews halfway through a connection where its margin is longer than that', () => {
        const session = opened(new slack.Settings().renewBefore(400_000));
        session.received(
            at(10),
            1,
            '{"type":"hello","debug_info":{"approximate_connection_time":600}}',
        );
        expect(session.deadline()).toEqual(at(300_010));
    });

    test('renews nothing while it asks for a connection or one opens, however often Slack greets', () => {
        const hello = '{"type":"hello","debug_info":{"approximate_connection_time":600}}';
        const session = opened(new slack.Settings().helloWithin(1_000_000));
        session.received(at(10), 1, hello);
        expect(session.tick(at(300_010)).map((effect) => effect.act)).toEqual(['open']);
        session.received(at(300_011), 1, hello);
        expect(session.tick(at(700_000))).toEqual([]);
        session.answered(at(700_001), { status: 200, headers: [], body: ok });
        session.received(at(700_002), 1, hello);
        expect(session.tick(at(1_000_002))).toEqual([]);
        expect(session.deadline()).toEqual(at(1_700_001));
    });

    test('goes on over the connection that took over, and renews it', () => {
        const session = opened();
        session.received(
            at(10),
            1,
            '{"type":"hello","debug_info":{"approximate_connection_time":600}}',
        );
        session.tick(at(300_010));
        session.answered(at(300_020), { status: 200, headers: [], body: ok });
        expect(session.closed(at(300_030), 1)).toEqual([]);
        session.received(at(300_040), 2, '{"type":"hello"}');
        expect(session.deadline()).toEqual(at(3_600_040));
    });
});
