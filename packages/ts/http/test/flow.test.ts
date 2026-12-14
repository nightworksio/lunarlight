// A conversation with a service held as values, run with any client.
import { inspect } from 'node:util';

import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    type Flow,
    HeaderError,
    type HttpRequest,
    type HttpResponse,
    MOST_RESPONSE,
    type Step,
    exposedBody,
    headerIn,
    httpRequest,
    linksOf,
    repeats,
    replacing,
    run,
} from '../src/index.ts';

function get(url: string): HttpRequest {
    return {
        method: 'GET',
        url: SecretText.of(url),
        headers: [],
        body: undefined,
        mostBytes: MOST_RESPONSE,
    };
}

test('a flow follows each page it is pointed to until it is done', async () => {
    let count = 0;
    const pages: Flow<number> = {
        start(): HttpRequest {
            count = 0;
            return get('https://api.example/items');
        },
        answer(response: HttpResponse): Step<number> {
            count++;
            const next = linksOf(response).find((link) => link.is('next'));
            return next === undefined
                ? { act: 'done', found: count }
                : { act: 'send', request: get(next.target().expose()) };
        },
    };
    const asked: string[] = [];
    const found = await run(pages, (request) => {
        asked.push(request.url.expose());
        const page = asked.length + 1;
        return Promise.resolve({
            status: 200,
            headers:
                asked.length < 3
                    ? [['Link', `<https://api.example/items?page=${page.toString()}>; rel=next`]]
                    : [],
            body: '',
        });
    });
    expect(found).toBe(3);
    expect(asked).toEqual([
        'https://api.example/items',
        'https://api.example/items?page=2',
        'https://api.example/items?page=3',
    ]);
});

test('a request is a value whose headers show nothing they carry', () => {
    const request: HttpRequest = {
        method: 'POST',
        url: SecretText.of('https://api.example/a'),
        headers: [
            ['Authorization', SecretText.of('Bearer ').andSecret(Secret.of('t'))],
            ['authorization', SecretText.of('x')],
        ],
        body: '{}',
        mostBytes: 10,
    };
    expect(headerIn(request, 'AUTHORIZATION')?.expose()).toBe('Bearer t');
    expect(headerIn(request, 'AUTHORIZATION')?.redacted()).toBe('Bearer [REDACTED]');
    expect(headerIn(request, 'accept')).toBeUndefined();
    expect(repeats(request)).toBe(false);
    expect(repeats(get('https://api.example'))).toBe(true);
    expect(repeats({ ...get('https://api.example'), method: 'HEAD' })).toBe(true);
    expect(MOST_RESPONSE).toBe(32 << 20);
});

test('a request is made with its headers given in order, each held to the header rule', () => {
    const url = SecretText.of('https://api.example/a');
    const made = httpRequest({
        method: 'POST',
        url,
        headers: [
            ['Accept', SecretText.of('application/json')],
            ['Authorization', SecretText.of('Bearer ').andSecret(Secret.of('t'))],
        ],
        body: '{}',
        mostBytes: 10,
    });
    expect(made.headers.map(([name, value]) => [name, value.expose()])).toEqual([
        ['Accept', 'application/json'],
        ['Authorization', 'Bearer t'],
    ]);
    expect([made.method, made.url, made.body, made.mostBytes]).toEqual(['POST', url, '{}', 10]);
    // What is left out is no header, no body, and the most an answer is read to.
    expect(httpRequest({ method: 'GET', url: SecretText.of('https://api.example') })).toEqual(
        get('https://api.example'),
    );
    const refused = () =>
        httpRequest({
            method: 'GET',
            url,
            headers: [
                ['Accept', SecretText.of('text/html')],
                ['User-Agent', SecretText.of('bot\r\nX-Admin: 1')],
            ],
        });
    expect(refused).toThrow(HeaderError);
    expect(refused).toThrow(expect.objectContaining({ kind: 'value', at: 3 }));
});

test('a header is set alone, in place of any of its name in any case', () => {
    const request: HttpRequest = {
        ...get('https://a.example/'),
        headers: [
            ['Accept', SecretText.of('x')],
            ['X-Kept', SecretText.of('k')],
            ['accept', SecretText.of('y')],
        ],
        repeatable: true,
    };
    const replaced = replacing(request, 'ACCEPT', SecretText.of('z'));
    expect(replaced.headers.map(([name, value]) => [name, value.expose()])).toEqual([
        ['X-Kept', 'k'],
        ['ACCEPT', 'z'],
    ]);
    expect([replaced.url.expose(), replaced.mostBytes, replaced.repeatable]).toEqual([
        'https://a.example/',
        MOST_RESPONSE,
        true,
    ]);
    expect(request.headers).toHaveLength(3);
});

test('a body that carries a credential is a secret the client exposes', () => {
    const sealed: HttpRequest = {
        ...get('https://api.example'),
        body: Secret.of('secret=hunter2'),
    };
    expect([exposedBody(sealed), JSON.stringify(sealed)]).toEqual([
        'secret=hunter2',
        expect.not.stringContaining('hunter2'),
    ]);
    expect([
        exposedBody({ ...sealed, body: '{}' }),
        exposedBody(get('https://api.example')),
    ]).toEqual(['{}', undefined]);
});

test('a body of bytes is sent as the bytes it is', () => {
    const bytes = Uint8Array.from([0, 0xff, 0x80]);
    expect(exposedBody({ ...get('https://push.example'), body: bytes })).toBe(bytes);
});

test('a request whose URL carries a token shows none of it', () => {
    const url = SecretText.of('https://api.telegram.example/bot')
        .andSecret(Secret.of('123:hunter2'))
        .and('/send');
    const request: HttpRequest = {
        ...get('https://api.example'),
        url,
        headers: [['Authorization', SecretText.of('Bearer ').andSecret(Secret.of('t0k'))]],
    };
    expect(request.url.expose()).toBe('https://api.telegram.example/bot123:hunter2/send');
    const shown = `${JSON.stringify(request)}${inspect(request, { depth: 9 })}${String(request.url)}`;
    expect(shown).not.toContain('hunter2');
    expect(shown).not.toContain('t0k');
    expect(shown).toContain('https://api.telegram.example/bot[REDACTED]/send');
    expect(JSON.stringify(replacing(request, 'X', SecretText.of('x')))).not.toContain('hunter2');
});

test('a conversation hands each sending its signal, and sends nothing once it is aborted', async () => {
    const giving = new AbortController();
    const signals: (AbortSignal | undefined)[] = [];
    const twice: Flow<string> = {
        start: () => get('https://api.example/1'),
        answer: (response): Step<string> =>
            response.status === 202
                ? { act: 'send', request: get('https://api.example/2') }
                : { act: 'done', found: 'found' },
    };
    const answered = await run(
        twice,
        (_, sending) => {
            signals.push(sending?.signal);
            return { status: signals.length === 1 ? 202 : 200, headers: [], body: '' };
        },
        { signal: giving.signal },
    );
    expect([answered, signals]).toEqual(['found', [giving.signal, giving.signal]]);
    const sent: string[] = [];
    const stopping: Flow<string> = {
        start: () => get('https://api.example/1'),
        answer: (): Step<string> => {
            giving.abort(new Error('given up'));
            return { act: 'send', request: get('https://api.example/2') };
        },
    };
    await expect(
        run(
            stopping,
            (request) => {
                sent.push(request.url.expose());
                return { status: 200, headers: [], body: '' };
            },
            { signal: giving.signal },
        ),
    ).rejects.toThrow('given up');
    expect(sent).toEqual(['https://api.example/1']);
});
