import { inspect } from 'node:util';

import { type HttpRequest, exposedBody, headerIn } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { kindOf, thrown } from '../../tools/thrown.ts';
import { Client, MOST_ANSWER_BYTES, Revocation } from '../src/index.ts';

const ENDPOINT = 'https://server.example.com/revoke';

/** The value of the header `name` of `request`, where it is sent. */
const header = (request: HttpRequest, name: string) => headerIn(request, name)?.expose();

/** RFC 6749's example client, with its secret. */
const rfcClient = () => Client.basic('s6BhdRkqt3', Secret.of('gX1fBat3bV'));

const answered = (body: string | null, status = 200, headers: [string, string][] = []) => ({
    status,
    headers,
    body,
});

describe('a revocation', () => {
    test('is the request of RFC 7009, section 2.1', () => {
        const request = Revocation.of(Secret.of('45ghiukldjahdnhzdauz'))
            .tokenTypeHint('refresh_token')
            .request(ENDPOINT, rfcClient());
        expect(request.method).toBe('POST');
        expect(request.url.expose()).toBe(ENDPOINT);
        expect(exposedBody(request)).toBe(
            'token=45ghiukldjahdnhzdauz&token_type_hint=refresh_token',
        );
        expect(header(request, 'Authorization')).toBe('Basic czZCaGRSa3F0MzpnWDFmQmF0M2JW');
        expect(header(request, 'Content-Type')).toBe('application/x-www-form-urlencoded');
        expect(header(request, 'Accept')).toBe('application/json');
        expect(request.mostBytes).toBe(MOST_ANSWER_BYTES);
        expect(inspect(request)).not.toContain('45ghiukldjahdnhzdauz');
    });

    test('names a public client after the token and what else it sends', () => {
        const request = Revocation.of(Secret.of('t'))
            .with('realm', 'example')
            .tokenTypeHint('access_token')
            .request(ENDPOINT, Client.public('app'));
        expect(exposedBody(request)).toBe(
            'token=t&realm=example&token_type_hint=access_token&client_id=app',
        );
        expect(
            exposedBody(
                Revocation.of(Secret.of('t')).request(ENDPOINT, Client.post('app', Secret.of('s'))),
            ),
        ).toBe('token=t&client_id=app&client_secret=s');
    });

    test("takes a grant's settings", () => {
        const request = Revocation.of(Secret.of('a b'))
            .tokenTypeHint('refresh_token')
            .order(['token_type_hint', 'client_id'])
            .encoding('unreserved')
            .within(512)
            .identified('app/2')
            .request(ENDPOINT, Client.basic('a:b', Secret.of('c d')));
        expect(exposedBody(request)).toBe('token_type_hint=refresh_token&token=a%20b');
        expect(request.mostBytes).toBe(512);
        expect(header(request, 'User-Agent')).toBe('app/2');
        expect(header(request, 'Authorization')).toBe(`Basic ${btoa('a%3Ab:c%20d')}`);
        const plain = 'http://oauth.internal/revoke';
        const revocation = Revocation.of(Secret.of('t'));
        expect(kindOf(() => revocation.request(plain, Client.public('app')))).toBe('bad_url');
        expect(revocation.allowingHttp().request(plain, Client.public('app')).url.expose()).toBe(
            plain,
        );
    });

    test('is refused where it cannot be sent', () => {
        const client = Client.public('app');
        for (const refused of [
            Revocation.of(Secret.of('')),
            Revocation.of(Secret.of('t')).tokenTypeHint(''),
            Revocation.of(Secret.of('t'))
                .tokenTypeHint('access_token')
                .tokenTypeHint('refresh_token'),
            Revocation.of(Secret.of('t')).with('token', 'u'),
            Revocation.of(Secret.of('t')).with('client_id', 'u'),
            Revocation.of(Secret.of('t')).order(['token', 'token']),
            Revocation.of(Secret.of('t')).identified('é'),
            Revocation.of(Secret.of('t')).within(Number.NaN),
        ]) {
            expect(kindOf(() => refused.request(ENDPOINT, client))).toBe('bad_setting');
        }
        expect(
            kindOf(() =>
                Revocation.of(Secret.of('t')).request(ENDPOINT, Client.basic('app', Secret.of(''))),
            ),
        ).toBe('bad_setting');
    });

    test("is previewed with its token and the client's secret left empty", () => {
        const preview = Revocation.of(Secret.of('45ghiukldjahdnhzdauz'))
            .tokenTypeHint('refresh_token')
            .preview(ENDPOINT, rfcClient());
        expect(preview.method).toBe('POST');
        expect(preview.url).toBe(ENDPOINT);
        expect(preview.body).toBe('token=&token_type_hint=refresh_token');
        expect(preview.headers.at(-1)).toEqual(['Authorization', `Basic ${btoa('s6BhdRkqt3:')}`]);
        expect(Revocation.of(Secret.of('')).preview(ENDPOINT, Client.public('app')).body).toBe(
            'token=&client_id=app',
        );
        expect(
            kindOf(() =>
                Revocation.of(Secret.of(''))
                    .tokenTypeHint('')
                    .preview(ENDPOINT, Client.public('app')),
            ),
        ).toBe('bad_setting');
    });

    test('is done at any success, whose body is not read', () => {
        for (const [status, body] of [
            [200, ''],
            [200, 'not json'],
            [200, '{"error":"invalid_token"}'],
            [204, ''],
            [299, ''],
            [200, null],
        ] as const) {
            expect(() => {
                Revocation.read(answered(body, status));
            }).not.toThrow();
        }
    });

    test('is refused, or waited for, as the service said', () => {
        const refusal = (body: string, status: number, headers: [string, string][] = []) =>
            thrown(() => {
                Revocation.read(answered(body, status, headers));
            });
        expect(
            refusal('{"error":"unsupported_token_type","error_description":"t"}', 400),
        ).toMatchObject({ kind: 'refused', status: 400, code: 'unsupported_token_type' });
        expect(refusal('{"error":"invalid_client"}', 401)).toMatchObject({
            code: 'invalid_client',
        });
        expect(refusal('', 503, [['Retry-After', '120']])).toMatchObject({
            kind: 'busy',
            status: 503,
            retryAfter: 120_000_000_000n,
        });
        expect(refusal('', 302)).toMatchObject({ kind: 'refused', code: undefined });
        expect(refusal('', 199)).toMatchObject({ kind: 'refused' });
    });
});
