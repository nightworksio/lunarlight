import { utf8 } from '@nightworksio/lunarlight-shared';
import { StoppedClock } from '@nightworksio/lunarlight-clock';

import { segmentAfter, shapes } from '@nightworksio/lunarlight-redact';
import * as secret from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    Answered,
    Cassette,
    Held,
    Matching,
    Recorder,
    REDACTED,
    Refused,
    Replay,
    Scrub,
    Secret,
    Sent,
    Strayed,
    Unanswered,
} from '../src/index.ts';
import { sent } from '../src/sent.ts';
import { source } from '../../tools/files.ts';
import { rejected } from '../../tools/thrown.ts';
import { answered, answeredWith, asked, askedWith, exposed, headers, sentWith } from './make.ts';

const NOTES = 'https://api.example/notes';
const KEY = 'hunter2-hunter2';
/** What the Rust crate records of the same conversation, whose client names its headers in capitals. */
const FILE = source('crates/lunarlight-cassette/tests/recording/notes.cassette');

/** A clock that stands still until it is moved. */
const stopped = () => new StoppedClock(new Date('2027-01-15T08:00:00.75Z'));

/** What a test expects `promise` to fail with. */
async function failure(promise: Promise<unknown>): Promise<Error> {
    return (await rejected(promise)) as Error;
}

/** The {@link Unanswered} that `promise` fails with. */
async function unanswered(promise: Promise<unknown>): Promise<Unanswered> {
    const error = await failure(promise);
    if (error instanceof Unanswered) {
        return error;
    }
    throw error;
}

/** A server that answers each request with the next of `answers`, and fails where one is an error. */
function scripted(...answers: (Response | Error)[]): typeof fetch {
    return async () => {
        await Promise.resolve();
        const next = answers.shift();
        if (next === undefined || next instanceof Error) {
            throw next ?? new Error('nothing more');
        }
        return next;
    };
}

const answer = (body: string): Response =>
    new Response(body, { status: 200, headers: { 'Content-Type': 'a/b' } });

const asking = { headers: { Authorization: `Bearer ${KEY}` } };

test('what was recorded is replayed without the secret', async () => {
    const timedOut = Object.assign(new Error('slow'), { name: 'TimeoutError' });
    const recorder = new Recorder(scripted(answer(`["${KEY}"]`), timedOut), stopped()).knows([
        Secret.of(KEY),
    ]);
    expect(await (await recorder.fetch(NOTES, asking)).text()).toBe(`["${KEY}"]`);
    expect(await failure(recorder.fetch(NOTES, asking))).toBe(timedOut);
    const made = recorder.cassette();
    const file = made.toJson();
    expect(
        file.replaceAll('authorization', 'Authorization').replace('content-type', 'Content-Type'),
    ).toBe(FILE);
    expect(exposed(Cassette.fromJson(file))).toEqual(exposed(made));
    const replay = new Replay(made);
    const played = await replay.fetch(NOTES, { headers: { Authorization: 'Bearer test' } });
    expect([played.status, played.headers.get('content-type'), await played.text()]).toEqual([
        200,
        'a/b',
        '["[REDACTED]"]',
    ]);
    const failed = await unanswered(replay.fetch(NOTES));
    expect([failed.name, failed.kind, failed.message, failed instanceof TypeError]).toEqual([
        'Unanswered',
        'timed_out',
        'it was recorded as unanswered',
        true,
    ]);
    expect(() => {
        replay.finish();
    }).not.toThrow();
});

test("a secret in a URL's path is not written, and the request still replays", async () => {
    const hook = `https://${['hooks', 'slack'].join('.')}.com/services/T0ABCDEFG/B0ABCDEFG/`;
    const reset = 'https://app.example/password/reset/';
    const token = ['n0tAr3al', 'Sec4etF0rAnyW3bh'].join('');
    const scrub = new Scrub().redacting({
        shapes: [...shapes, segmentAfter('reset', '/password/reset/')],
    });
    const recorder = new Recorder(scripted(answer('ok'), answer('<form>')), stopped()).scrubbing(
        scrub,
    );
    await recorder.fetch(`${hook}${token}`, { method: 'POST', body: '{}' });
    await recorder.fetch(`${reset}${token}`);
    const made = recorder.cassette();
    expect(made.exchanges.map(({ request }) => request.url)).toEqual([
        `${hook}${REDACTED}`,
        `${reset}${REDACTED}`,
    ]);
    expect(made.toJson()).not.toContain(token);
    const replay = new Replay(made);
    const other = ['s3cond', 'Sec4etF0rAnyW3bh'].join('');
    expect((await replay.fetch(`${hook}${other}`, { method: 'POST', body: '{}' })).status).toBe(
        200,
    );
    expect((await replay.fetch(`${reset}${other}`)).status).toBe(200);
    expect(() => {
        replay.finish();
    }).not.toThrow();
});

test('a name and a time are written where that was asked for', async () => {
    const clock = stopped();
    const slow: typeof fetch = async () => {
        await Promise.resolve();
        clock.advance(48);
        return answer('');
    };
    const recorder = new Recorder(slow, clock)
        .naming()
        .timing()
        .knows([Secret.named('API_TOKEN', KEY), Secret.of('other'), Secret.of('')]);
    await recorder.fetch(`${NOTES}?other=1`, asking);
    const [exchange] = recorder.cassette().exchanges;
    expect(exchange?.latencyMs).toBe(48);
    expect(exchange?.request.headers).toEqual([['authorization', 'Bearer [REDACTED:API_TOKEN]']]);
    expect(exchange?.request.url).toBe(`${NOTES}?[REDACTED]=1`);
    const unnamed = new Recorder(slow, clock).knows([Secret.named('API_TOKEN', KEY)]);
    await unnamed.fetch(NOTES, asking);
    expect(unnamed.cassette().exchanges[0]?.request.headers).toEqual([
        ['authorization', 'Bearer [REDACTED]'],
    ]);
    expect(unnamed.cassette().exchanges[0]?.latencyMs).toBeUndefined();
    const longer = new Recorder(slow, clock)
        .naming()
        .knows([Secret.named('SHORT', 'ab'), Secret.named('LONG', 'abc')]);
    await longer.fetch(`${NOTES}?abc`);
    expect(longer.cassette().exchanges[0]?.request.url).toBe(`${NOTES}?[REDACTED:LONG]`);
});

test('why no connection was made is recorded and played back', async () => {
    for (const [why, kept] of [
        ['timed_out', 'timed_out'],
        ['untrusted', 'untrusted'],
        ['other', undefined],
        ['unresolved', undefined],
    ] as const) {
        const down = Object.assign(new Error('down'), { kind: 'unconnected', unconnected: why });
        const recorder = new Recorder(scripted(down), stopped());
        await expect(recorder.fetch(NOTES)).rejects.toBe(down);
        const made = recorder.cassette();
        expect(made.exchanges[0]?.unconnected, why).toBe(kept);
        expect(made.toJson().includes('"unconnected": '), why).toBe(kept !== undefined);
        const replay = new Replay(made);
        await expect(replay.fetch(NOTES)).rejects.toMatchObject({
            kind: 'unconnected',
            unconnected: kept ?? 'other',
        });
        replay.finish();
    }
    expect(new Unanswered('broken', 'cut off').unconnected).toBeUndefined();
});

test('a time that goes back is none, and one past what 32 bits hold the longest', async () => {
    for (const [step, latency] of [
        [-5, 0],
        [0, 0],
        [0xffff_ffff, 0xffff_ffff],
        [0x1_0000_0000, 0xffff_ffff],
    ] as const) {
        const clock = stopped();
        const moving: typeof fetch = async () => {
            await Promise.resolve();
            clock.advance(step);
            return answer('');
        };
        const recorder = new Recorder(moving, clock).timing();
        await recorder.fetch(NOTES);
        expect(recorder.cassette().exchanges[0]?.latencyMs, String(step)).toBe(latency);
    }
});

test('a cassette is recorded at the time its first request began, in whole seconds', async () => {
    const clock = stopped();
    const slow: typeof fetch = async () => {
        await Promise.resolve();
        clock.advance(2000);
        return answer('');
    };
    const recorder = new Recorder(slow, clock);
    await recorder.fetch(NOTES);
    await recorder.fetch(NOTES);
    expect(recorder.cassette().recordedAt).toEqual(new Date('2027-01-15T08:00:00Z'));
});

test('a secret that survives is not handed over', async () => {
    const echoed = KEY.replaceAll('-', '&#45;');
    const recorder = new Recorder(scripted(answer(echoed)), stopped()).knows([Secret.of(KEY)]);
    await recorder.fetch(NOTES, asking);
    const refusal = (() => {
        try {
            recorder.cassette();
        } catch (error) {
            return error as Refused;
        }
        throw new Error('handed over');
    })();
    expect([refusal.kind, refusal.places.map(String)]).toEqual([
        'leak',
        ['exchange 0, in the body of the response'],
    ]);
    expect(JSON.stringify(recorder)).not.toContain(KEY);
});

test('a time the format does not write leaves the recording undated', async () => {
    const first = Date.parse('0000-01-01T00:00:00Z');
    const last = Date.parse('9999-12-30T22:00:00Z');
    for (const [at, dated] of [
        [Number.NaN, undefined],
        [first - 1, undefined],
        [first, first],
        [last, last],
        [last + 1, undefined],
    ] as const) {
        const clock = { now: () => new Date(at) };
        const recorder = new Recorder(scripted(answer('ok')), clock).timing();
        await recorder.fetch(NOTES);
        const made = recorder.cassette();
        expect(made.exchanges.map(({ latencyMs }) => latencyMs)).toEqual([0]);
        expect(made.recordedAt?.getTime()).toBe(dated);
    }
});

test('a request nobody has an answer for yet is not recorded, in the order it was made', async () => {
    let release: (response: Response) => void = () => undefined;
    const held = new Promise<Response>((resolve) => {
        release = resolve;
    });
    const waiting: typeof fetch = (input) =>
        input instanceof Request && input.method === 'POST' ? held : Promise.resolve(answer(''));
    const recorder = new Recorder(waiting, stopped());
    const empty = recorder.cassette();
    expect(empty.exchanges).toEqual([]);
    expect(empty.recordedAt?.toISOString()).toBe('2027-01-15T08:00:00.000Z');
    const first = recorder.fetch(NOTES, { method: 'POST', body: 'a' });
    await recorder.fetch(NOTES);
    expect(recorder.cassette().exchanges.map(({ request }) => request.method)).toEqual(['GET']);
    release(answer(''));
    await first;
    expect(recorder.cassette().exchanges.map(({ request }) => request.method)).toEqual([
        'POST',
        'GET',
    ]);
    expect(exposed(recorder.cassette().exchanges[0]?.request.body)).toEqual({
        bytes: utf8('a'),
        scrubbed: false,
    });
});

test('a failure is recorded as far as the error says it got', async () => {
    const kinds: readonly (readonly [unknown, string])[] = [
        [Object.assign(new TypeError('no'), { kind: 'unconnected' }), 'unconnected'],
        [new TypeError('fetch failed'), 'broken'],
        [Object.assign(new Error('x'), { kind: 'lost' }), 'broken'],
        ['thrown', 'broken'],
        [null, 'broken'],
    ];
    for (const [error, kind] of kinds) {
        // What a client throws need not be an Error.
        const failing: typeof fetch = () =>
            Promise.resolve().then(() => {
                throw error;
            });
        const recorder = new Recorder(failing, stopped());
        await failure(recorder.fetch(NOTES));
        expect(recorder.cassette().exchanges[0]?.answer, String(error)).toBe(kind);
    }
});

test('a request the client says no client sends is not recorded: it was never sent', async () => {
    const unsendable = Object.assign(new TypeError('no'), { kind: 'unsendable' });
    const failing: typeof fetch = () =>
        Promise.resolve().then(() => {
            throw unsendable;
        });
    const recorder = new Recorder(failing, stopped());
    expect(await failure(recorder.fetch(NOTES))).toBe(unsendable);
    expect(recorder.cassette().exchanges).toEqual([]);
});

test('a request fetch does not make is refused in words that quote nothing of it', async () => {
    const recorder = new Recorder(scripted(answer('')), stopped());
    const replay = new Replay(new Cassette([]));
    const url = 'its URL, which is none, or has a login in it';
    const option = 'its method, a header or another of its options';
    const cases: readonly (readonly [() => Promise<unknown>, string])[] = [
        [() => recorder.fetch(`no url ${KEY}`), url],
        [() => recorder.fetch(`https://user:${KEY}@api.example/`), url],
        [() => recorder.fetch(NOTES, { headers: { authorization: `Bearer ${KEY}\nx` } }), option],
        [() => recorder.fetch(NOTES, { method: `${KEY} x` }), option],
        [() => replay.fetch(new Request(NOTES), { headers: { 'x-key': `${KEY}\nx` } }), option],
    ];
    for (const [fetching, at] of cases) {
        const refused = await unanswered(fetching());
        expect([refused.kind, refused.message, refused.cause]).toEqual([
            'unsendable',
            `fetch makes no request of it, for ${at}`,
            undefined,
        ]);
        expect(refused.stack).not.toContain(KEY);
    }
    // None was sent, so none is an exchange, and none is one a replay was asked for.
    expect(recorder.cassette().exchanges).toEqual([]);
    replay.finish();
});

test('what no reader takes is refused', async () => {
    const url = 'ftp://api.example/';
    const recorder = new Recorder(scripted(answer('')), stopped()).scrubbing(new Scrub().atMost(0));
    await recorder.fetch(url);
    const refusal = (() => {
        try {
            recorder.cassette();
        } catch (error) {
            return error as Refused;
        }
        throw new Error('written');
    })();
    expect([refusal.kind, refusal.message]).toEqual([
        'format',
        'exchanges[0].request.url in the cassette is not an absolute URL without a login or a fragment',
    ]);
});

test('a header received is written as a field-value, or left out', async () => {
    // A fetch of a test's own, which trims nothing, as a host's may not.
    const padded = answer('');
    Object.defineProperty(padded, 'headers', {
        value: [
            ['x-note', '7 '],
            ['x-padded', '\t a b \t'],
            ['x-name', 'Zoë'],
            ['x-control', 'a\u0001b'],
            ['x spaced', 'c'],
            ['x-blank', '  '],
            ['content-type', 'a/b'],
        ],
    });
    const names = ['x-note', 'x-padded', 'x-name', 'x-control', 'x spaced', 'x-blank'];
    const scrub = names.reduce((kept, name) => kept.keeping(name), new Scrub());
    const recorder = new Recorder(scripted(padded), stopped()).scrubbing(scrub);
    await recorder.fetch(NOTES);
    const made = recorder.cassette();
    const kept = made.exchanges[0]?.answer;
    expect(kept instanceof Answered ? kept.headers : kept).toEqual([
        ['x-note', '7'],
        ['x-padded', 'a b'],
        ['x-name', 'Zoë'],
        ['x-blank', ''],
        ['content-type', 'a/b'],
    ]);
    expect(Cassette.fromJson(made.toJson())).toEqual(made);
});

test('the machine tells the time where no clock is given', async () => {
    const before = Date.now();
    const recorder = new Recorder(scripted(answer('')));
    await recorder.fetch(NOTES);
    const at = recorder.cassette().recordedAt?.getTime() ?? 0;
    expect(at).toBeGreaterThanOrEqual(Math.floor(before / 1000) * 1000);
    expect(at).toBeLessThanOrEqual(Date.now());
});

test('what strayed is shown without its credentials', async () => {
    const replay = new Replay(Cassette.fromJson(FILE));
    const refused = await unanswered(replay.fetch(`${NOTES}/token/${KEY}`, { method: 'PUT' }));
    expect([refused.kind, refused.message]).toEqual([
        'refused',
        'the cassette holds no answer to it',
    ]);
    const strayed = (() => {
        try {
            replay.finish();
        } catch (error) {
            return error as Strayed;
        }
        throw new Error('finished');
    })();
    expect(strayed.message).toBe(
        'what was asked is not what the cassette holds\n' +
            '- asked, and not recorded: PUT https://api.example/notes/token/[REDACTED]\n' +
            '- recorded, and not asked: GET https://api.example/notes (exchange 0)\n' +
            '- recorded, and not asked: GET https://api.example/notes (exchange 1)',
    );
    expect(strayed.lines.map(({ said }) => JSON.stringify(said))).toEqual([
        '{"id":"cassette.strayed.unmatched","arguments":{"request":null}}',
        '{"id":"cassette.strayed.unused","arguments":{"request":null,"exchange":0}}',
        '{"id":"cassette.strayed.unused","arguments":{"request":null,"exchange":1}}',
    ]);
    expect([strayed.name, strayed.unmatched, strayed.unused]).toEqual([
        'Strayed',
        ['PUT https://api.example/notes/token/[REDACTED]'],
        [
            [0, 'GET https://api.example/notes'],
            [1, 'GET https://api.example/notes'],
        ],
    ]);
});

test('a stray the test lets be refused does not fail it, and an exchange not asked for does', async () => {
    const strays = new Replay(Cassette.fromJson(FILE)).repeating().straysAnswered();
    const refused = await unanswered(strays.fetch(NOTES, { method: 'DELETE' }));
    expect(refused.kind).toBe('refused');
    strays.finish();
    const unused = new Replay(Cassette.fromJson(FILE)).straysAnswered();
    await unanswered(unused.fetch(NOTES, { method: 'DELETE' }));
    await unused.fetch(NOTES);
    expect(() => {
        unused.finish();
    }).toThrow(
        'what was asked is not what the cassette holds\n' +
            '- recorded, and not asked: GET https://api.example/notes (exchange 1)',
    );
});

test('a replay answers as fetch does: a body that is none, and a status that has none', async () => {
    const left = answeredWith(answered(200, ''), { body: { omitted: 'too_long' as const } });
    const empty = answered(204, '');
    const cassette = new Cassette([
        { request: asked(NOTES), answer: left },
        { request: asked(NOTES), answer: empty },
        {
            request: asked(NOTES),
            answer: answered(201, 'x', headers('Set-Cookie: a=1', 'Set-Cookie: b=2')),
        },
    ]);
    const replay = new Replay(cassette);
    expect((await replay.fetch(NOTES)).body).toBeNull();
    const none = await replay.fetch(new URL(NOTES));
    expect([none.status, none.body]).toEqual([204, null]);
    const cookies = await replay.fetch(new Request(NOTES));
    expect([cookies.status, cookies.headers.getSetCookie(), await cookies.text()]).toEqual([
        201,
        ['a=1', 'b=2'],
        'x',
    ]);
    replay.finish();
});

test('a request is read as fetch sends it', async () => {
    expect(exposed(await sent('https://a.example/x#y'))).toEqual({
        method: 'GET',
        url: 'https://a.example/x#y',
        headers: [],
        body: new Uint8Array(),
    });
    const posted = await sent(new URL('https://u:p@a.example/'), {
        method: 'post',
        headers: [
            ['X-A', '1'],
            ['X-A', '2'],
        ],
        body: new URLSearchParams({ a: 'b c' }),
    });
    expect(exposed(posted)).toEqual({
        method: 'POST',
        url: 'https://u:p@a.example/',
        headers: [
            ['X-A', '1'],
            ['X-A', '2'],
        ],
        body: utf8('a=b+c'),
    });
    expect((await sent('https://a.example/', { method: 'patch', body: null })).method).toBe(
        'patch',
    );
    const request = new Request('https://a.example/', {
        method: 'PUT',
        headers: new Headers({ 'X-B': '1' }),
        body: 'z',
    });
    expect(exposed(await sent(request, { headers: { 'X-C': '2' } }))).toEqual({
        method: 'PUT',
        url: 'https://a.example/',
        headers: [['x-c', '2']],
        body: utf8('z'),
    });
    expect(
        (await sent('https://a.example/', { headers: new Headers({ 'X-D': '3' }) })).headers,
    ).toEqual([['x-d', '3']]);
});

test('a replay that repeats answers again and asks for nothing', async () => {
    const cassette = new Cassette([
        { request: asked(NOTES), answer: answered(200, 'a') },
        { request: asked(`${NOTES}/b`), answer: answered(200, 'b') },
    ]);
    const replay = new Replay(cassette).repeating();
    expect(await (await replay.fetch(NOTES)).text()).toBe('a');
    expect(await (await replay.fetch(NOTES)).text()).toBe('a');
    replay.finish();
    const strict = new Replay(cassette);
    await strict.fetch(NOTES);
    await failure(strict.fetch(NOTES));
    expect(() => {
        strict.finish();
    }).toThrow(Strayed);
});

test('an exchange that answered is compared again only where exchanges repeat', async () => {
    const played = async (repeating: boolean, asks: number): Promise<[string[], number]> => {
        let compared = 0;
        const counting = new Matching().body(() => {
            compared += 1;
            return true;
        });
        const exchanges = ['1', '2', '3'].map((body) => ({
            request: asked(NOTES),
            answer: answered(200, body),
        }));
        // A request past the last exchange is refused, and its refusal is among what is answered.
        const replay = new Replay(new Cassette(exchanges)).matching(counting).straysAnswered();
        const { fetch } = repeating ? replay.repeating() : replay;
        const bodies: string[] = [];
        for (let ask = 0; ask < asks; ask += 1) {
            bodies.push(await fetch(NOTES).then((response) => response.text(), String));
        }
        replay.finish();
        return [bodies, compared];
    };
    expect(await played(true, 5)).toEqual([['1', '2', '3', '3', '3'], 5]);
    const [bodies, compared] = await played(false, 4);
    expect([bodies.slice(0, 3), compared]).toEqual([['1', '2', '3'], 3]);
    expect(bodies[3]).toContain('the cassette holds no answer to it');
});

/** A request with what `fetch` would send. */
const request = (
    url: string,
    body = '',
    more: Partial<{ method: string; headers: [string, string][] }> = {},
) => new Sent(more.method ?? 'GET', url, more.headers ?? [], utf8(body));

test('a url and a body are compared by what they say', () => {
    const recorded = askedWith(asked('https://api.example/notes/1?a=b%20c&d=1'), {
        body: new Held(utf8('{"a":[1,"x[REDACTED]"],"b":"[REDACTED]","c":"d"}')),
    });
    const same = new Matching().path('/notes/{id}').query(['a']);
    const cases: [string, string, boolean][] = [
        ['/notes/2?a=b+c', '{"c":"d","b":[],"a":[1,"xy"]}', true],
        ['/notes/2?a=b', '{"c":"d","b":[],"a":[1,"xy"]}', false],
        ['/notes/2?a=b+c&a=b+c', '{"c":"d","b":[],"a":[1,"xy"]}', false],
        ['/notes?a=b+c', '{"c":"d","b":[],"a":[1,"xy"]}', false],
        ['/notes/2?a=b+c', '{"c":"d","b":[],"a":[1,"xy",2]}', false],
        ['/notes/2?a=b+c', '{"c":"d","b":[],"a":[2,"xy"]}', false],
        ['/notes/2?a=b+c', '{"c":"d","b":[],"e":[1,"xy"]}', false],
        ['/notes/2?a=b+c', '{"c":1,"b":[],"a":[1,"xy"]}', false],
        ['/notes/2?a=b+c', '{"c":"d","b":[],"a":[1,"xy"],"e":1}', false],
        ['/notes/2?a=b+c', '{"c":"d","b":[],"a":{"0":1,"1":"xy"}}', false],
        ['/notes/2?a=b+c', '{"c":"d","b":[],"a":[1,2]}', false],
        ['/notes/2?a=b+c', '["c"]', false],
        ['/notes/2?a=b+c', 'x', false],
    ];
    for (const [url, body, matches] of cases) {
        expect(
            same.matches(recorded, request(`https://api.example${url}`, body)),
            `${url} ${body}`,
        ).toBe(matches);
    }
    expect(
        new Matching().matches(
            recorded,
            request('https://api.example/notes/1?a=b%20c&d=1', '{"c":"d","b":1,"a":[1,"x"]}'),
        ),
    ).toBe(true);
    expect(
        new Matching().matches(
            recorded,
            request('https://api.example/notes/1?a=b%20c&d=1', '{"c":"d","b":1,"a":[1,"x"]', {
                method: 'POST',
            }),
        ),
    ).toBe(false);
    const valued = askedWith(asked(NOTES), { body: new Held(utf8('{"a":1,"b":null}')) });
    expect(new Matching().matches(valued, request(NOTES, '{"b":null,"a":1}'))).toBe(true);
    expect(new Matching().matches(valued, request(NOTES, '{"b":false,"a":1}'))).toBe(false);
    expect(new Matching().matches(valued, request(NOTES, '{"b":null,"c":1}'))).toBe(false);
});

test('a template is no prefix, and a path is no other', () => {
    const recorded = asked('https://api.example/a/1');
    for (const [template, path, fitting] of [
        ['/a/{id}', '/a/2', true],
        ['/a/{id}', '/a/2/b', false],
        ['/b/{id}', '/a/2', false],
        ['/{a}/{id}', '/b/2', true],
        ['/a/{id}', '/a/', false],
        ['/a/{id}', '/a/.', false],
        ['/a/{id}', '/a/..', false],
        ['/a/{id}', '/a/%2E', false],
        ['/a/{id}', '/a/.%2e', false],
        ['/a/{id}', '/a/...', true],
        ['/{a}/{id}', '/./2', false],
        ['/a/{id}', '/a/\u{1F600}', true],
        ['/a/x{id}y', '/a/xy', false],
        ['/a/{id}', '/a/x{id}y', true],
    ] as const) {
        const matching = new Matching().path(template);
        expect(
            matching.matches(recorded, request(`https://api.example${path}`)),
            `${template} ${path}`,
        ).toBe(fitting);
    }
    for (const [template, recordedPath, path, fitting] of [
        ['/a/{x}-{y}', '/a/1-2', '/a/b-c-d', true],
        ['/a/{x}-{y}', '/a/1-2', '/a/-c', false],
        ['/a/{x}-{y}', '/a/1-2', '/a/b-', false],
        ['/a/{x}-{y}', '/a/1-2', '/a/bc', false],
        ['/a/{x}-{y}', '/a/1-2', '/a/\u{1F600}-c', true],
        ['/a/v{x}.{y}z', '/a/v1.2z', '/a/vb.cz', true],
        ['/a/v{x}.{y}z', '/a/v1.2z', '/a/vb.c', false],
        ['/a/v{x}.{y}z', '/a/v1.2z', '/a/b.cz', false],
        ['/a/v{x}.{y}z', '/a/v1.2z', '/a/vb.cq', false],
        ['/a/v{x}.{y}z', '/a/v1.2z', '/a/vb.z', false],
        ['/a/{x}.json', '/a/1.json', '/a/2.xml', false],
        ['/a/{x}-{y}', '/a/1-2', '/a/\u{1F600}-', false],
        ['/a/{x}-{y}', '/a/1-2', '/a/\u{1F600}', false],
        ['/a/{x}-{y}', '/a/1-2', '/a/-\u{1F600}', false],
        ['/a/{x}-{y}', '/a/1-2', '/a/\u{1F600}--', true],
        ['/a/{x}-{y}', '/a/1-2', '/a/--\u{1F600}', true],
        ['/a/{x}/', '/a/1/', '/a/2/', true],
        ['/a/{x}/', '/a/1/', '/a/2/b', false],
    ] as const) {
        expect(
            new Matching()
                .path(template)
                .matches(
                    asked(`https://api.example${recordedPath}`),
                    request(`https://api.example${path}`),
                ),
            `${template} ${path}`,
        ).toBe(fitting);
    }
    expect(
        new Matching().matches(asked('https://api.example'), request('https://api.example/')),
    ).toBe(true);
    expect(new Matching().matches(asked('/a'), request('/a'))).toBe(true);
    // A URL without a scheme is all path, and an empty query is no query.
    expect(new Matching().path('/a/{id}').matches(asked('/a/1'), request('/a/2'))).toBe(true);
    expect(
        new Matching().matches(asked('https://api.example/a'), request('https://api.example/a?')),
    ).toBe(true);
    expect(
        new Matching().matches(
            asked('https://api.example/a?b'),
            request('https://api.example/a?c'),
        ),
    ).toBe(false);
    expect(
        new Matching()
            .query([])
            .matches(asked('https://api.example/a?b'), request('https://api.example/a?c')),
    ).toBe(true);
});

test('a query of more than a form holds is the same as none, recorded or asked', () => {
    const most = 1000;
    const url = (fields: number) => `https://api.example/s?q=a${'&p'.repeat(fields - 1)}`;
    const matching = new Matching().query(['q']);
    const cases: [recorded: number, sent: number, matches: boolean][] = [
        [most, most, true],
        [most, 1, true],
        [1, most, true],
        [most + 1, most + 1, false],
        [most + 1, 1, false],
        [1, most + 1, false],
    ];
    for (const [recorded, sent, matches] of cases) {
        expect(
            matching.matches(asked(url(recorded)), request(url(sent))),
            `${recorded} recorded and ${sent} sent`,
        ).toBe(matches);
    }
    const keyless = new Matching().query([]);
    expect(keyless.matches(asked(url(1)), request(url(most)))).toBe(true);
    expect(keyless.matches(asked(url(1)), request(url(most + 1)))).toBe(false);
    const long = `https://api.example/s?q=a&p=${'v'.repeat(1024 * 1024)}`;
    expect(matching.matches(asked(long), request(long))).toBe(false);
});

test('a header is compared where the test says so, every value of it', () => {
    const recorded = asked(NOTES, headers('Accept: a', 'accept: b', 'X: [REDACTED]'));
    const matching = new Matching().header('ACCEPT').header('x');
    const sent = (...pairs: [string, string][]) => request(NOTES, '', { headers: pairs });
    expect(matching.matches(recorded, sent(['accept', 'a'], ['Accept', 'b'], ['x', 'y']))).toBe(
        true,
    );
    expect(matching.matches(recorded, sent(['accept', 'a'], ['x', 'y']))).toBe(false);
    expect(matching.matches(recorded, sent(['accept', 'b'], ['accept', 'a'], ['x', 'y']))).toBe(
        false,
    );
    expect(matching.matches(recorded, sent(['accept', 'a'], ['accept', 'b']))).toBe(false);
    expect(new Matching().matches(recorded, sent())).toBe(true);
});

test('a test may compare bodies itself, and a body that is no text is compared as it is', () => {
    const recorded = asked(NOTES);
    const first = new Matching().body(
        (held, body) => 'bytes' in held && held.bytes.length === 0 && body[0] === 0x61,
    );
    expect(first.matches(recorded, request(NOTES, 'abc'))).toBe(true);
    expect(first.matches(recorded, request(NOTES, 'bc'))).toBe(false);
    expect(first.path('/a').header('x').query(['q']).matches(recorded, request(NOTES, 'abc'))).toBe(
        true,
    );
    const binary = askedWith(asked(NOTES), {
        body: new Held(Uint8Array.of(0xff, ...utf8('[REDACTED]'))),
    });
    const sentBytes = (bytes: Uint8Array) => sentWith(request(NOTES), { body: bytes });
    expect(
        new Matching().matches(binary, sentBytes(Uint8Array.of(0xff, ...utf8('[REDACTED]')))),
    ).toBe(true);
    expect(new Matching().matches(binary, sentBytes(Uint8Array.of(0xff, 0x61)))).toBe(false);
    expect(
        new Matching().matches(
            askedWith(asked(NOTES), { body: { omitted: 'too_long' } }),
            sentBytes(Uint8Array.of(0xff)),
        ),
    ).toBe(true);
    expect(new Matching().matches(asked(NOTES), sentBytes(Uint8Array.of(0xff)))).toBe(false);
});

test('a recorder knows a secret by the secret package’s type, and writes its marker', () => {
    expect([Secret, REDACTED]).toEqual([secret.Secret, secret.REDACTED]);
    expect(Secret).toBe(secret.Secret);
});
