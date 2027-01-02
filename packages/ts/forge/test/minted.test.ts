// A GitHub App's tokens made by its key, as the Rust crate makes them: what the shared vectors,
// which hold the requests and the tokens lent, do not say of the key, the JWT and the hosts.
import { inspect } from 'node:util';

import { PrivateKey, type Sign } from '@nightworksio/lunarlight-crypto';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import { type HttpRequest, type HttpResponse, misdirectedTo } from '@nightworksio/lunarlight-http';
import { SecretBytes, SecretText } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { rejected } from '../../tools/thrown.ts';
import { Api, App, Moment, Narrowing } from '../src/index.ts';
import { refused } from './thrown.ts';

/** RFC 7515's RSA key of appendix A.2, as the vectors name an app's private key. */
const PKCS1 = (() => {
    const named = vectorsOf('forge').find(({ path }) => path === 'app/jwt/client-id.json');
    return (named?.input as { key: { pkcs1: string } }).key.pkcs1;
})();

/** The bytes the text `base64` is. */
function bytes(base64: string): SecretBytes {
    return SecretBytes.of(fromBase64(base64) ?? new Uint8Array());
}

const KEY = PrivateKey.fromPkcs1(bytes(PKCS1));

/** What RFC 8410 writes before the 32 bytes of an Ed25519 key's seed. */
const ED25519 = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
];

/** A signer whose signature is told from anything else. */
const sign: Sign = () => Promise.resolve(new Uint8Array(32).fill(0xa5));

const clock = { now: () => new Date('2026-11-16T12:00:00Z') };

/** GitHub's answer of a token, and a sender that gives it, keeping each request. */
function minted(...answers: HttpResponse[]): [HttpRequest[], (one: HttpRequest) => HttpResponse] {
    const sent: HttpRequest[] = [];
    const body = '{"token": "ghs_secret", "expires_at": "2026-11-16T13:00:00Z"}';
    return [
        sent,
        (request) => {
            sent.push(request);
            return answers.shift() ?? { status: 201, headers: [], body };
        },
    ];
}

describe("an app's tokens", () => {
    test('and its JWT go to the host of the API alone', async () => {
        for (const [api, own, other] of [
            [Api.github(), 'https://api.github.com/x', 'https://evil.example/'],
            [
                Api.at('github', 'https://ghe.example:8443/api/v3'),
                'https://ghe.example/x',
                'http://ghe.example/x',
            ],
            [
                Api.atAllowingHttp('github', 'http://127.0.0.1:3000/api/v3'),
                'http://127.0.0.1:3000/x',
                'http://127.0.0.2:3000/x',
            ],
        ] as const) {
            const [sent, send] = minted();
            const tokens = api.minting(App.of('1'), KEY, { id: 7 }).through(send, sign, clock);
            const lent = await tokens.token();
            const carrying = api.token(lent.token()).request('GET', `${api.base()}/rate_limit`);
            expect(sent).toHaveLength(1);
            for (const request of [...sent, carrying]) {
                expect(misdirectedTo(request, SecretText.of(own))).toBeUndefined();
                expect(misdirectedTo(request, SecretText.of(other))).toBeDefined();
            }
        }
    });

    test('show nothing of the key, the JWT or a token', async () => {
        const jwt = (await App.of('Iv1').sign(sign, KEY, Moment.of(clock.now()))).expose();
        const body = JSON.stringify({ message: `cannot decode ${jwt}` });
        const made = Api.github().minting(App.of('Iv1'), KEY, { id: 7 });
        const [, send] = minted(
            { status: 401, headers: [], body },
            {
                status: 201,
                headers: [],
                body: '{"token": "ghs_secret", "expires_at": "2026-11-16T13:00:00Z"}',
            },
        );
        const tokens = made.through(send, sign, clock);
        const error = await tokens.token().then(
            () => undefined,
            (thrown: unknown) => thrown,
        );
        const lent = await tokens.token();
        const signature = jwt.split('.')[2] ?? '';
        expect(signature.length).toBeGreaterThan(40);
        for (const shown of [
            ...[made, tokens, lent].flatMap((one) => [inspect(one), JSON.stringify(one)]),
            String(error),
            inspect(error),
            JSON.stringify(error),
        ]) {
            expect(shown).not.toContain('ghs_secret');
            expect(shown).not.toContain(signature);
            expect(shown).not.toContain(PKCS1.slice(40, 60));
        }
        const named = { issuer: 'Iv1', installed: { id: 7 }, base: 'https://api.github.com' };
        expect([made.toJSON(), tokens.toJSON()]).toEqual([named, named]);
    });

    test('that cannot be made are refused before anything is sent', () => {
        const github = Api.github();
        const app = App.of('1');
        for (const api of [Api.gitlab(), Api.codeberg()]) {
            expect(refused(() => api.minting(app, KEY, { id: 7 })).kind).toBe('unsupported');
        }
        expect(refused(() => github.minting(App.of(''), KEY, { id: 7 })).kind).toBe('empty');
        expect(refused(() => github.minting(app, KEY, { repository: 'app' })).kind).toBe(
            'bad_repository',
        );
        const seeded = [...ED25519, ...Array.from({ length: 32 }, () => 5)];
        const ed25519 = PrivateKey.fromPkcs8(SecretBytes.of(Uint8Array.from(seeded)));
        const unfit = refused(() => github.minting(app, ed25519, { id: 7 }));
        expect(unfit.kind).toBe('unsigned');
        expect(unfit.crypto).toMatchObject({ kind: 'wrong_key' });
        const made = github.minting(app, KEY, { id: 7 });
        expect(refused(() => made.narrowed(new Narrowing().repository('a/b'))).kind).toBe(
            'bad_name',
        );
    });

    test('whose installation is known are asked for again, and a refusal of it is thrown', async () => {
        const made = Api.github().minting(App.of('1'), KEY, { repository: 'acme/app' });
        const body = '{"token": "ghs_secret", "expires_at": "2026-11-16T12:00:10Z"}';
        const [sent, send] = minted(
            { status: 200, headers: [], body: '{"id": 7}' },
            { status: 201, headers: [], body },
            { status: 500, headers: [], body: '{}' },
        );
        const source = made.through(send, sign, clock);
        await source.token();
        const error = await rejected(source.token());
        expect(error).toMatchObject({ status: 500 });
        expect(sent).toHaveLength(3);
    });

    test('are none of an API at a host no secret is bound to', () => {
        const api = Api.at('github', 'https://a_b.example/api/v3');
        expect(refused(() => api.minting(App.of('1'), KEY, { id: 7 })).kind).toBe('bad_url');
    });
});
