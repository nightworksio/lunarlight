// A conversation with a service held as values, run with any client.
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    MOST_RESPONSE,
    type Step,
    exposedBody,
    headerIn,
    linksOf,
    repeats,
    run,
} from '../src/index.ts';

function get(url: string): HttpRequest {
    return { method: 'GET', url, headers: [], body: undefined, mostBytes: MOST_RESPONSE };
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
        asked.push(request.url);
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
        url: 'https://api.example/a',
        headers: [
            ['Authorization', SecretText.of('Bearer ').thenSecret(Secret.of('t'))],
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
