import { StoppedClock } from '@nightworksio/lunarlight-clock';
import {
    type HttpRequest,
    type HttpResponse,
    headerIn,
    misdirectedTo,
} from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { thrown } from '../../tools/thrown.ts';
import {
    type KeepingMetadata,
    MOST_ANSWER_BYTES,
    ProviderMetadata,
    WellKnown,
} from '../src/index.ts';

const ISSUER = 'https://id.example';
const URL = 'https://id.example/.well-known/openid-configuration';

/** The issuer's metadata, naming the token endpoint `token`, that may be kept for ten minutes. */
const naming = (token: string): HttpResponse => ({
    status: 200,
    headers: [['Cache-Control', 'max-age=600']],
    body: JSON.stringify({ issuer: ISSUER, token_endpoint: `${ISSUER}/${token}` }),
});

const clock = new StoppedClock(new Date('2026-01-01T00:00:00Z'));

/** The metadata of `issuer` at the place OpenID Connect Discovery names, kept as `keeping` says. */
const of = (issuer: string, keeping: KeepingMetadata = {}) =>
    new ProviderMetadata(WellKnown.OPENID_CONFIGURATION, issuer, keeping);

describe('ProviderMetadata', () => {
    test('is fetched from where the issuer publishes it', () => {
        const kept = of(ISSUER);
        expect([kept.issuer, kept.url]).toEqual([ISSUER, URL]);
        const server = new ProviderMetadata(WellKnown.OAUTH_AUTHORIZATION_SERVER, `${ISSUER}/a`);
        expect(server.url).toBe('https://id.example/.well-known/oauth-authorization-server/a');
        for (const refused of ['http://id.example', 'https://id.example?a=b']) {
            expect(thrown(() => of(refused))).toMatchObject({ kind: 'bad_url' });
        }
        expect(thrown(() => of('https://id..example'))).toMatchObject({
            kind: 'bad_url',
            fault: 'host',
            endpoint: 'metadata',
        });
        expect(thrown(() => of(ISSUER, { least: -1 }))).toStrictEqual(
            new RangeError('the times metadata is kept by are not negative'),
        );
        const none = of(ISSUER, { least: 0, most: 0, last: 0, between: 0 });
        expect(none.url).toBe(URL);
    });

    test('is asked for at the host of its issuer alone', async () => {
        const sent: HttpRequest[] = [];
        const kept = of(ISSUER);
        await kept.metadata((request) => {
            sent.push(request);
            return Promise.resolve(naming('one'));
        }, clock);
        const [request] = sent;
        if (request === undefined) {
            throw new Error('nothing was sent');
        }
        expect([request.method, request.url.expose(), request.mostBytes]).toEqual([
            'GET',
            URL,
            MOST_ANSWER_BYTES,
        ]);
        expect(headerIn(request, 'accept')?.expose()).toBe('application/json');
        const led = (url: string) => misdirectedTo(request, SecretText.of(url))?.kind;
        expect(led('https://id.example/elsewhere')).toBeUndefined();
        expect(led('https://evil.example/.well-known/openid-configuration')).toBe('unlisted');
        expect(led('http://id.example/.well-known/openid-configuration')).toBe('plain');
    });

    test('has one request under way at a time, which who comes meanwhile waits for', async () => {
        let asked = 0;
        let answer: (response: HttpResponse) => void = () => undefined;
        const kept = of(ISSUER);
        const send = () => {
            asked += 1;
            return new Promise<HttpResponse>((settle) => {
                answer = settle;
            });
        };
        const first = kept.metadata(send, clock);
        const second = kept.metadata(send, clock);
        answer(naming('one'));
        const given = await Promise.all([first, second]);
        expect(given.map((metadata) => metadata.tokenEndpoint())).toEqual([
            `${ISSUER}/one`,
            `${ISSUER}/one`,
        ]);
        expect(asked).toBe(1);
    });

    test('answers who comes while it is fetched again with what it keeps', async () => {
        const now = new StoppedClock(new Date('2026-01-01T00:00:00Z'));
        const kept = of(ISSUER);
        await kept.metadata(() => Promise.resolve(naming('one')), now);
        now.advance(601_000);
        let answer: (response: HttpResponse) => void = () => undefined;
        const again = kept.metadata(
            () =>
                new Promise<HttpResponse>((settle) => {
                    answer = settle;
                }),
            now,
        );
        const meanwhile = await kept.metadata(() => Promise.reject(new Error('sent twice')), now);
        expect(meanwhile.tokenEndpoint()).toBe(`${ISSUER}/one`);
        answer(naming('two'));
        expect((await again).tokenEndpoint()).toBe(`${ISSUER}/two`);
    });
});
