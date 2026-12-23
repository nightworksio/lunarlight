import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    type Flow,
    HeaderError,
    header,
    headerValues,
    type HttpRequest,
    malformed,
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
        ['X-Token', 'é\0', 'value', 0],
        ['X-Token', 'a\0é', 'value', 1],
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

test('a value is a field-value of RFC 9110 in ASCII, and a name any token', () => {
    for (const [value, at] of [
        [' a', 0],
        ['a ', 1],
        ['\t', 0],
        [' ', 0],
        ['a\t', 1],
        ['a\u0001b', 1],
        ['del\u007f', 3],
        ['e\u001f ', 1],
        ['café', 3],
        ['é', 0],
        ['bot/€\n', 4],
        ['a\ud800', 1],
    ] as const) {
        expect([unwritable('X', value)?.kind, unwritable('X', value)?.at], value).toEqual([
            'value',
            at,
        ]);
    }
    const kept = [
        ["!#$%&'*+-.^_`|~0aZ", 'tab\tand space cafe~'],
        ['X-Empty', ''],
        ['X-One', '!'],
    ] as const;
    let request = get();
    for (const [name, value] of kept) {
        request = withHeader(request, name, SecretText.of(value));
    }
    expect(unsendable(request)).toBeUndefined();
    expect(request.headers.map(([name, value]) => [name, value.expose()])).toEqual(kept);
});

test('a header received is malformed only where RFC 9110 refuses it', () => {
    for (const value of ['café', 'é', 'a\tb €', '', '\u0080']) {
        expect(malformed('X-Note', value), value).toBeUndefined();
    }
    for (const [name, value, kind, at] of [
        ['X-Note', 'café ', 'value', 5],
        ['X-Note', ' é', 'value', 0],
        ['X-Note', 'é\r\n', 'value', 2],
        ['X-Note', 'a\u007f', 'value', 1],
        ['X-Nöte', 'a', 'name', 3],
        ['', 'a', 'name', 0],
    ] as const) {
        const fault = malformed(name, value);
        expect([fault?.kind, fault?.at], `${name}: ${value}`).toEqual([kind, at]);
    }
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
    const fault = unsendable(request) as HeaderError;
    expect([fault.kind, fault.at]).toEqual(['name', 1]);
    expect(unsendable(withJson(request, '{}'))?.kind).toBe('name');
    expect(unsendable(get([['X-C', SecretText.of('c\n')]]))?.message).toBe(
        "a header's value is ASCII, with no control byte but a tab and no white space at either end, at byte 1",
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

test('a header received is found in any case of ASCII: its first value, or every one in order', () => {
    const headers = [
        ['Vary', 'Accept'],
        ['Host', 'a.example'],
        ['VARY', 'Origin'],
    ] as const;
    expect(header(headers, 'vary')).toBe('Accept');
    expect(headerValues(headers, 'vary')).toEqual(['Accept', 'Origin']);
    expect(headerValues(headers, 'Date')).toEqual([]);
});

test('a header refused says which part is wrong, and at which byte', () => {
    const named = new HeaderError('name', 2);
    expect([named.name, named.message]).toEqual([
        'HeaderError',
        "a header's name is a token of RFC 9110, at byte 2",
    ]);
    expect(new HeaderError('value', 0).message).toBe(
        "a header's value is ASCII, with no control byte but a tab and no white space at either end, at byte 0",
    );
});

test('a fault in a named secret names the secret and never its value', () => {
    const token = ['tok', '\u0001', 'en'].join('');
    const bearing = (value: string, name?: string): SecretText =>
        SecretText.of('Bearer ').andSecret(new Secret(value, name));
    const named = refused(() => withHeader(get(), 'Authorization', bearing(token, 'FORGE_TOKEN')));
    expect([named.kind, named.at, named.secretName]).toEqual(['value', 10, 'FORGE_TOKEN']);
    expect(named.message).toBe(
        "a header's value is ASCII, with no control byte but a tab and no white space at either end, at byte 10, in the secret FORGE_TOKEN",
    );
    expect(named.message).not.toContain('tok');
    // A value written as one is refused the same where the request is asked about.
    const written = get([['Authorization', bearing(token, 'FORGE_TOKEN')]]);
    expect((unsendable(written) as HeaderError).secretName).toBe('FORGE_TOKEN');
    // A secret past ASCII is named at its first byte, after a scheme counted in UTF-8 bytes.
    const wide = SecretText.of('Kéy ').andSecret(Secret.named('API_KEY', 'caf\u00e9'));
    expect(refused(() => withHeader(get(), 'X-Key', wide)).at).toBe(1);
    const after = SecretText.of('Key ').andSecret(Secret.named('API_KEY', 'caf\u00e9'));
    const past = refused(() => withHeader(get(), 'X-Key', after));
    expect([past.at, past.secretName]).toEqual([7, 'API_KEY']);
});

test('a fault outside a named secret names none', () => {
    const fault = (name: string, value: SecretText): string | undefined =>
        refused(() => withHeader(get(), name, value)).secretName;
    const token = (value: string): SecretText =>
        SecretText.of('Bearer ').andSecret(Secret.named('TOKEN', value));
    expect(fault('Authorization', token(''))).toBeUndefined();
    expect(fault('Authorization', token('abc').and('\n'))).toBeUndefined();
    expect(
        fault('Authorization', SecretText.of('Bearer ').andSecret(Secret.of('a\u0001b'))),
    ).toBeUndefined();
    expect(fault('X Key', token('\n'))).toBeUndefined();
    expect(unwritable('X', 'a\n')?.secretName).toBeUndefined();
    expect(unsendable(get([['Authorization', token('abc')]]))).toBeUndefined();
});

test('a stand-in for a token is sent as the token would be and shown by its name', () => {
    const value = SecretText.of('Bearer ').andSecret(Secret.standIn('FORGE_TOKEN'));
    const request = withHeader(get(), 'Authorization', value);
    expect(unsendable(request)).toBeUndefined();
    expect(request.headers.map(([, held]) => held.redacted())).toEqual([
        'Bearer [REDACTED:FORGE_TOKEN]',
    ]);
});
