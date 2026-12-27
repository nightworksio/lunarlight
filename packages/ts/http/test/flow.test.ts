// A conversation with a service held as values, run with any client.
import { inspect } from 'node:util';

import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    type Flow,
    HeaderError,
    HttpRequest,
    type HttpResponse,
    type RequestParts,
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
import { partsOf } from './parts.ts';

function get(url: string): HttpRequest {
    return new HttpRequest({ method: 'GET', url: SecretText.of(url) });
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
    const request = new HttpRequest({
        method: 'POST',
        url: SecretText.of('https://api.example/a'),
        headers: [
            ['Authorization', SecretText.of('Bearer ').andSecret(Secret.of('t'))],
            ['authorization', SecretText.of('x')],
        ],
        body: '{}',
        mostBytes: 10,
    });
    expect(headerIn(request, 'AUTHORIZATION')?.expose()).toBe('Bearer t');
    expect(headerIn(request, 'AUTHORIZATION')?.redacted()).toBe('Bearer [REDACTED]');
    expect(headerIn(request, 'accept')).toBeUndefined();
    expect(repeats(request)).toBe(false);
    expect(repeats(get('https://api.example'))).toBe(true);
    expect(repeats(get('https://api.example').with({ method: 'HEAD' }))).toBe(true);
    expect(MOST_RESPONSE).toBe(32 << 20);
});

test('nothing that walks a request finds a part of it', () => {
    const request = new HttpRequest({
        method: 'POST',
        url: SecretText.of('https://api.example/a?token=given'),
        headers: [['Authorization', SecretText.of('Bearer given')]],
        body: 'key=given',
    });
    expect(Object.keys(Object.assign({}, request))).toEqual([]);
    expect(Object.keys(structuredClone(request))).toEqual([]);
    expect(inspect(request, { customInspect: false, showHidden: true })).not.toContain('given');
    expect(inspect(request)).not.toContain('given');
    // It is changed by its parts all the same, and one that is not named stays.
    const changed = new HttpRequest(request, { method: 'PUT', body: undefined });
    expect([changed.method, changed.url, changed.body]).toEqual(['PUT', request.url, undefined]);
    expect(changed.headers).toEqual(request.headers);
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
    const least = httpRequest({ method: 'GET', url: SecretText.of('https://api.example') });
    expect(partsOf(least)).toEqual(partsOf(get('https://api.example')));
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
    const request = httpRequest({
        method: 'GET',
        url: SecretText.of('https://a.example/'),
        headers: [
            ['Accept', SecretText.of('x')],
            ['X-Kept', SecretText.of('k')],
            ['accept', SecretText.of('y')],
        ],
        repeatable: true,
    });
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
    const sealed = get('https://api.example').with({ body: Secret.of('secret=hunter2') });
    expect([exposedBody(sealed), JSON.stringify(sealed)]).toEqual([
        'secret=hunter2',
        expect.not.stringContaining('hunter2'),
    ]);
    expect([
        exposedBody(sealed.with({ body: '{}' })),
        exposedBody(get('https://api.example')),
    ]).toEqual(['{}', undefined]);
});

test('a body of bytes is sent as the bytes it is', () => {
    const bytes = Uint8Array.from([0, 0xff, 0x80]);
    expect(exposedBody(get('https://push.example').with({ body: bytes }))).toBe(bytes);
});

test('a request whose URL carries a token shows none of it', () => {
    const url = SecretText.of('https://api.telegram.example/bot')
        .andSecret(Secret.of('123:hunter2'))
        .and('/send');
    const request = httpRequest({
        method: 'GET',
        url,
        headers: [['Authorization', SecretText.of('Bearer ').andSecret(Secret.of('t0k'))]],
    });
    expect(request.url.expose()).toBe('https://api.telegram.example/bot123:hunter2/send');
    const shown = `${JSON.stringify(request)}${inspect(request, { depth: 9 })}${String(request.url)}`;
    expect(shown).not.toContain('hunter2');
    expect(shown).not.toContain('t0k');
    expect(shown).toContain('https://api.telegram.example/bot[REDACTED]/send');
    expect(JSON.stringify(replacing(request, 'X', SecretText.of('x')))).not.toContain('hunter2');
});

test('a request is shown without its query, its headers by name and its body by its length', () => {
    const bound = Secret.named('KEY', 'hunter2').onlyTo(['api.example']);
    const request = httpRequest({
        method: 'POST',
        url: SecretText.of('https://api.example/v1?token=given'),
        headers: [
            ['X-Note', SecretText.of(Secret.named('NOTE', 'kept'))],
            ['X-Kind', SecretText.of('plain')],
            ['Authorization', SecretText.of('Bearer given')],
        ],
        body: 'caf\u{e9}',
        mostBytes: 9,
        carries: SecretText.of(bound).carried(),
    });
    expect(String(request)).toBe('POST https://api.example/v1?[REDACTED]');
    expect(JSON.parse(JSON.stringify(request))).toEqual({
        method: 'POST',
        url: 'https://api.example/v1?[REDACTED]',
        headers: [
            ['X-Note', '[REDACTED:NOTE]'],
            ['X-Kind', 'plain'],
            ['Authorization', 'Bearer [REDACTED]'],
        ],
        body: '5 bytes',
        mostBytes: 9,
        repeatable: false,
        carries: [{ name: 'KEY', hosts: ['api.example'] }],
    });
    expect(inspect(request, { depth: 9 })).toMatch(/^HttpRequest \{/u);
    expect(inspect(request, { depth: 9 })).not.toMatch(/given|kept|caf|hunter2/u);
    const length = (body: HttpRequest['body']): unknown =>
        (request.with({ body }).toJSON() as Record<string, unknown>)['body'];
    expect([undefined, new Uint8Array([1]), Secret.of('ab')].map(length)).toEqual([
        '0 bytes',
        '1 byte',
        '2 bytes',
    ]);
    const unnamed = request.with({
        carries: SecretText.of(Secret.of('x').onlyTo(['a.example'])).carried(),
    });
    expect(JSON.stringify(unnamed)).toContain('{"name":null,"hosts":["a.example"]}');
});

test('a request is changed in what its change names, and a copy of its fields is none', () => {
    const request = httpRequest({
        method: 'POST',
        url: SecretText.of('https://api.example/v1'),
        headers: [['X-Note', SecretText.of('kept')]],
        body: 'a',
        mostBytes: 9,
    });
    const changed = request.with({ body: undefined, repeatable: true });
    expect(changed).toBeInstanceOf(HttpRequest);
    expect([changed.body, changed.repeatable, changed.mostBytes, changed.headers]).toEqual([
        undefined,
        true,
        9,
        request.headers,
    ]);
    expect([request.body, request.repeatable]).toEqual(['a', false]);
    // A copy of its parts has no printer of its own and is no request, so no client takes it.
    const taken: RequestParts extends HttpRequest ? true : false = false;
    expect(taken).toBe(false);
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
