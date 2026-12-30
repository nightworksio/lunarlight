import { utf8 } from '@nightworksio/lunarlight-shared';

import { format, inspect } from 'node:util';

import { expect, test } from 'vitest';

import {
    Answered,
    Asked,
    Cassette,
    Held,
    Recorder,
    Replay,
    Scrub,
    Sent,
    Strayed,
} from '../src/index.ts';

const KEY = 'specimen-value-1234';
const URL = `https://u:${KEY}@api.example/notes?key=${KEY}`;
const HEADERS: [string, string][] = [
    ['Authorization', `Bearer ${KEY}`],
    ['Set-Cookie', `id=${KEY}`],
];

/** Every type of this package that can hold a credential, each holding one everywhere it can. */
async function holders(): Promise<unknown[]> {
    const sent = new Sent('POST', URL, HEADERS, utf8(`password=${KEY}`));
    const body = new Held(utf8(`{"token":"${KEY}"}`));
    const asked = new Asked('POST', URL, HEADERS, new Held(utf8(`password=${KEY}`)));
    const answered = new Answered(200, HEADERS, body);
    const exchange = { request: asked, answer: answered, latencyMs: 3 };
    const cassette = new Cassette([exchange]);
    const plain = `https://api.example/notes?key=${KEY}`;
    const recorder = new Recorder(() =>
        Promise.resolve(new Response(`{"token":"${KEY}"}`, { headers: HEADERS })),
    );
    await recorder.fetch(plain, {
        method: 'POST',
        headers: HEADERS,
        body: `password=${KEY}`,
    });
    const replayed = new Asked('POST', plain, HEADERS, new Held(utf8(`password=${KEY}`)));
    const replay = new Replay(new Cassette([{ request: replayed, answer: answered }]));
    const played = await replay.fetch(plain, { method: 'POST', body: `password=${KEY}` });
    const strayed = new Replay(cassette);
    await strayed.fetch(URL).catch(() => undefined);
    let finished: unknown;
    try {
        strayed.finish();
    } catch (error) {
        finished = error;
    }
    return [
        sent,
        body,
        asked,
        answered,
        exchange,
        { recordedAt: new Date(0), exchanges: [exchange] },
        cassette,
        recorder,
        new Scrub().knowing([KEY]).replacing(KEY, 'gone'),
        replay,
        played,
        finished,
    ];
}

/** `holder` cloned as `structuredClone` clones it, or null where it cannot be. */
function cloned(holder: unknown): unknown {
    try {
        return structuredClone(holder);
    } catch {
        return null;
    }
}

test('no showing a program has shows a credential', async () => {
    const all = await holders();
    expect(all[all.length - 1]).toBeInstanceOf(Strayed);
    for (const holder of all) {
        const shown = [
            JSON.stringify(holder),
            String(holder),
            `(${holder as string})`,
            inspect(holder),
            inspect(holder, { depth: Infinity }),
            inspect(holder, { showHidden: true, depth: Infinity }),
            inspect(holder, { customInspect: false, depth: Infinity }),
            inspect(holder, { showHidden: true, customInspect: false, depth: Infinity }),
            format('%s %o %O %j', holder, holder, holder, holder),
            format(holder),
            JSON.stringify(cloned(holder)),
            inspect(cloned(holder), { showHidden: true, depth: Infinity }),
            JSON.stringify(Object.entries(holder as object)),
        ];
        for (const one of shown) {
            expect(one).not.toContain(KEY);
        }
    }
});

test('a log shows the method, the URL without credentials, the names of headers and a length', () => {
    const body = new Held(utf8('password=abc'), true);
    expect(inspect(body)).toBe("Held { bytes: '12 bytes', scrubbed: true }");
    expect(inspect(new Held(utf8('a'), false))).toBe("Held { bytes: '1 byte', scrubbed: false }");
    expect(inspect(new Asked('POST', URL, HEADERS, body))).toBe(
        "Asked {\n  method: 'POST',\n  url: 'https://[REDACTED]@api.example/notes?[REDACTED]',\n" +
            "  headers: [ 'Authorization', 'Set-Cookie' ],\n" +
            "  body: Held { bytes: '12 bytes', scrubbed: true }\n}",
    );
    expect(inspect(new Answered(201, HEADERS, { omitted: 'secret' }))).toBe(
        "Answered {\n  status: 201,\n  headers: [ 'Authorization', 'Set-Cookie' ],\n  body: { omitted: 'secret' }\n}",
    );
    expect(inspect(new Sent('post', URL, HEADERS, utf8('ab')))).toBe(
        "Sent {\n  method: 'POST',\n  url: 'https://[REDACTED]@api.example/notes?[REDACTED]',\n" +
            "  headers: [ 'Authorization', 'Set-Cookie' ],\n  body: '2 bytes'\n}",
    );
    expect(inspect(new Sent('post', URL, [], utf8('a')))).toContain("body: '1 byte'");
    expect(JSON.stringify(new Asked('GET', URL, HEADERS, body))).toBe('{"method":"GET"}');
    expect(JSON.stringify(body)).toBe('{"scrubbed":true}');
});

test('a recorder shows nothing it holds, and a scrub what it keeps and none of what it knows', async () => {
    const recorder = new Recorder(() => Promise.resolve(new Response('')));
    await recorder.fetch(`https://api.example/?key=${KEY}`);
    expect([inspect(recorder), JSON.stringify(recorder)]).toEqual(['Recorder {}', '{}']);
    const scrub = new Scrub().knowing([KEY]).keeping('x-kept').showing('x-shown').atMost(3);
    const kept = (JSON.parse(JSON.stringify(new Scrub())) as { headers: string[] }).headers;
    expect(kept).toContain('set-cookie');
    expect(JSON.parse(JSON.stringify(scrub))).toEqual({
        keys: null,
        shapes: null,
        ids: null,
        headers: [...kept, 'x-kept'],
        shown: ['x-shown'],
        longest: 3,
    });
    expect(inspect(scrub)).toMatch(
        /^Scrub \{\n {2}keys: null,\n {2}shapes: null,\n {2}ids: null,\n {2}headers: \[/,
    );
});

test('a response a replay answers with is shown by its status and the names of its headers', async () => {
    const cassette = new Cassette([
        {
            request: new Asked('GET', 'https://api.example/', [], new Held(new Uint8Array())),
            answer: new Answered(201, HEADERS, new Held(utf8('x'))),
        },
    ]);
    const replay = new Replay(cassette);
    const played = await replay.fetch('https://api.example/');
    expect(played).toBeInstanceOf(Response);
    expect(inspect(played)).toBe(
        "Response { status: 201, headers: [ 'authorization', 'set-cookie' ] }",
    );
    expect([played.headers.get('authorization'), await played.text()]).toEqual([
        'Bearer ' + KEY,
        'x',
    ]);
    replay.finish();
});

test('what is held out of sight is read through its accessors', () => {
    const body = new Held(utf8('a'));
    expect([body.bytes, body.scrubbed]).toEqual([utf8('a'), false]);
    const asked = new Asked('GET', URL, HEADERS, body);
    expect([asked.method, asked.url, asked.headers, asked.body]).toEqual([
        'GET',
        URL,
        HEADERS,
        body,
    ]);
    expect(asked.body).toBe(body);
    expect(Object.isFrozen(asked.headers)).toBe(true);
    const answered = new Answered(200, HEADERS, body);
    expect([answered.status, answered.headers, answered.body]).toEqual([200, HEADERS, body]);
    expect(answered.body).toBe(body);
    expect(Object.isFrozen(answered.headers)).toBe(true);
    const sent = new Sent('get', URL, HEADERS, utf8('b'));
    expect([sent.method, sent.url, sent.headers, sent.body]).toEqual([
        'GET',
        URL,
        HEADERS,
        utf8('b'),
    ]);
    expect(Object.isFrozen(sent.headers)).toBe(true);
    // A long s is no `s` of ASCII, though JavaScript's capitals make it one.
    const methods = [
        'delete',
        'get',
        'head',
        'options',
        'post',
        'put',
        'patch',
        'M-search',
        'po\u017ft',
    ];
    expect(methods.map((method) => new Sent(method, URL).method)).toEqual([
        'DELETE',
        'GET',
        'HEAD',
        'OPTIONS',
        'POST',
        'PUT',
        'patch',
        'M-search',
        'po\u017ft',
    ]);
    const bare = new Sent('patch', URL);
    expect([bare.method, bare.headers, bare.body]).toEqual(['patch', [], new Uint8Array()]);
});
