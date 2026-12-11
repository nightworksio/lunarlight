import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    type Flow,
    HeaderError,
    type HttpRequest,
    MOST_RESPONSE,
    replacing,
    run,
    unsendable,
    unwritable,
    withHeader,
    withHeaders,
    withJson,
} from '../src/index.ts';

// Held to the answers the Rust crate's unit tests hold it to; the shared vectors hold the rest.

function get(headers: HttpRequest['headers'] = []): HttpRequest {
    return {
        method: 'GET',
        url: SecretText.of('https://api.example/'),
        headers,
        body: undefined,
        mostBytes: MOST_RESPONSE,
    };
}

function refused(make: () => unknown): HeaderError {
    try {
        make();
    } catch (error) {
        if (error instanceof HeaderError) {
            return error;
        }
        throw error;
    }
    throw new Error('the header was taken');
}

test('a header that cannot be written as one is refused where it is given, without itself', () => {
    const secret = ['hunter', '2'].join('');
    const held = (value: string): SecretText => SecretText.of(Secret.of(value));
    for (const [name, value, kind, at] of [
        ['X-Token', `${secret}\r\nX-Admin: 1`, 'value', secret.length],
        ['X-Token', 'a\nb', 'value', 1],
        ['X-Token', '\rb', 'value', 0],
        ['X-Token', 'é\0', 'value', 2],
        ['', 'a', 'name', 0],
        ['X Token', 'a', 'name', 1],
        ['X-Token:', 'a', 'name', 7],
        ['X-Töken', 'a', 'name', 3],
        [`X-${secret}\n`, 'a\n', 'name', secret.length + 2],
    ] as const) {
        for (const give of [withHeader, replacing]) {
            const error = refused(() => give(get(), name, held(value)));
            expect([error.kind, error.at], `${name}: ${value}`).toEqual([kind, at]);
            expect(error.message).not.toContain(secret);
        }
    }
});

test('a value is a field-value of RFC 9110, and a name any token', () => {
    for (const [value, at] of [
        [' a', 0],
        ['a ', 1],
        ['\t', 0],
        [' ', 0],
        ['a\t', 1],
        ['a\u0001b', 1],
        ['del\u007f', 3],
        ['é\u001f ', 2],
    ] as const) {
        expect([unwritable('X', value)?.kind, unwritable('X', value)?.at], value).toEqual([
            'value',
            at,
        ]);
    }
    const kept = [
        ["!#$%&'*+-.^_`|~0aZ", 'tab\tand space é~'],
        ['X-Empty', ''],
        ['X-One', 'é'],
    ] as const;
    let request = get();
    for (const [name, value] of kept) {
        request = withHeader(request, name, SecretText.of(value));
    }
    expect(unsendable(request)).toBeUndefined();
    expect(request.headers.map(([name, value]) => [name, value.expose()])).toEqual(kept);
});

test('headers given together are added in order, and the first refused is thrown', () => {
    const given = withHeaders(get([['Accept', SecretText.of('text/html')]]), [
        ['X-A', SecretText.of('a')],
        ['X-B', SecretText.of('b')],
    ]);
    expect(given.headers.map(([name, value]) => `${name}: ${value.expose()}`)).toEqual([
        'Accept: text/html',
        'X-A: a',
        'X-B: b',
    ]);
    expect(withHeaders(get(), [])).toEqual(get());
    const error = refused(() =>
        withHeaders(get(), [
            ['X-A', SecretText.of('a')],
            ['X-B', SecretText.of('b\r\nX-Admin: 1')],
            ['X C', SecretText.of('c')],
        ]),
    );
    expect([error.kind, error.at]).toEqual(['value', 1]);
});

test('a request written as a value is not sent where a header of it cannot be written', async () => {
    const request = get([
        ['Accept', SecretText.of('text/html')],
        ['X B', SecretText.of('b')],
        ['X-C', SecretText.of('c\n')],
    ]);
    expect([unsendable(request)?.kind, unsendable(request)?.at]).toEqual(['name', 1]);
    expect(unsendable(withJson(request, '{}'))?.kind).toBe('name');
    expect(unsendable(get([['X-C', SecretText.of('c\n')]]))?.message).toBe(
        "a header's value holds no control byte but a tab, and no white space at either end, at byte 1",
    );
    const sent: HttpRequest[] = [];
    const once: Flow<number> = {
        start: () => request,
        answer: () => ({ act: 'done', found: 1 }),
    };
    const error = await run(once, (asked) => {
        sent.push(asked);
        return { status: 200, headers: [], body: '' };
    }).catch((thrown: unknown) => thrown);
    expect(error).toBeInstanceOf(HeaderError);
    expect(sent).toEqual([]);
});
