// What the package hands a module, and how it reads the answers, with a module of its own making that
// records each request and answers what it is told to.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret } from '@nightworksio/lunarlight-secret';
import { afterEach, expect, test } from 'vitest';

import {
    type Seen,
    type Verified,
    BotFrameworkEndorsement,
    IdToken,
    PrivateKey,
    Refused,
    Unsigned,
    botFrameworkEndorsement,
    checkIdToken,
    once,
    release,
    screenIdToken,
    sign,
    useWasm,
    verify,
    verifyBotFramework,
    verifyToken,
    whyNot,
    whyNotCheckingIdTokens,
    whyNotSigning,
} from '../src/index.ts';
import { endorsement as ownEndorsement } from '../src/bot-framework.ts';
import { checkIdToken as ownCheck, screenIdToken as ownScreen } from '../src/id-token.ts';
import { sign as ownSign } from '../src/sign.ts';
import { VERSION } from '../src/wasm.ts';
import { PRIVATE_PEM } from './signed.ts';

afterEach(async () => {
    await useWasm(undefined);
});

interface Asked {
    readonly request?: unknown;
    readonly secrets?: readonly string[];
    readonly body?: Uint8Array;
    readonly until?: string;
    readonly released?: true;
}

/** A module that records what it is asked, and answers `proven`, or throws `failure`. */
function fake(
    proven: object = { proof: 'signed', id: 'acme:1', until: null, key: null, digest: 'ab' },
    failure?: unknown,
    subject: string | null = 's',
    keyId: string | null = 'k',
) {
    const asked: Asked[] = [];
    const handle = { proven: () => JSON.stringify(proven) };
    const answer = () => {
        if (failure !== undefined) {
            throw failure as Error;
        }
        return handle;
    };
    const module = {
        versions: () =>
            JSON.stringify({
                webhook: VERSION,
                'webhook-id-token': VERSION,
                'webhook-sign': VERSION,
            }),
        verify: (request: string, body: Uint8Array, secrets: string[]) => {
            asked.push({ request: JSON.parse(request), secrets, body });
            return answer();
        },
        verifyToken: (request: string, secrets: string[]) => {
            asked.push({ request: JSON.parse(request), secrets });
            return answer();
        },
        checkIdToken: (request: string, secrets: string[]) => {
            asked.push({ request: JSON.parse(request), secrets });
            const verified = answer();
            return {
                said: () => JSON.stringify({ issuer: 'i', subject, proven }),
                claim: (name: string) => (name === 'repository' ? 'org/plugin' : undefined),
                verified: () => verified,
            };
        },
        screenIdToken: (request: string, secrets: string[]) => {
            asked.push({ request: JSON.parse(request), secrets });
            answer();
            return JSON.stringify({ issuer: 'i', key_id: keyId });
        },
        checkBotFramework: (request: string, secrets: string[]) => {
            asked.push({ request: JSON.parse(request), secrets });
            const verified = answer();
            return {
                said: () => JSON.stringify({ issuer: 'i', subject: null, proven }),
                claim: (name: string) => (name === 'serviceurl' ? 'https://s.example/' : undefined),
                verified: () => verified,
            };
        },
        botFrameworkEndorsement: (jwks: string, channel: string) => {
            asked.push({ request: { jwks: JSON.parse(jwks) as unknown, channel } });
            answer();
            return JSON.stringify({ endorsed: ['a', null], passed_over: ['b'] });
        },
        release: (given: unknown, seen: Pick<Seen, 'release'>) => {
            asked.push({ released: true });
            expect(given).toBe(handle);
            return seen.release('acme:1');
        },
        once: (given: unknown, seen: Pick<Seen, 'insert'>, until: string) => {
            asked.push({ until });
            expect(given).toBe(handle);
            return seen.insert('acme:1', new Date(until)).then((fresh) => {
                if (!fresh) {
                    throw Object.assign(new Error('the delivery was accepted before'), {
                        kind: 'replayed',
                    });
                }
                return handle;
            });
        },
        sign: (request: string, body: Uint8Array, secrets: string[]) => {
            asked.push({ request: JSON.parse(request), secrets, body });
            if (failure !== undefined) {
                throw failure as Error;
            }
            return JSON.stringify([['x-signature', 'v1=00']]);
        },
    };
    return { module, asked };
}

const failed = (kind: string, message: string, detail: Record<string, string> = {}) =>
    Object.assign(new Error(message), { kind, detail });
const NOW = new Date('2026-01-01T00:00:00Z');
const body = new TextEncoder().encode('a');
const delivery = {
    headers: [['x', 'y']] as [string, string][],
    body,
    keys: [{ secret: Secret.of('s'), id: 'k' }],
    clock: new StoppedClock(NOW),
};

test('the version is the one of the package', () => {
    const manifest = JSON.parse(
        readFileSync(join(import.meta.dirname, '../package.json'), 'utf8'),
    ) as {
        version: string;
    };
    expect(VERSION).toBe(manifest.version);
});

test('a delivery is handed over as the module reads it', async () => {
    const { module, asked } = fake({
        proof: 'signed',
        id: 'acme:1',
        until: '2026-01-01T00:05:00Z',
        key: 'k',
        digest: 'ab',
    });
    expect(await useWasm(Promise.resolve(module))).toBe(true);
    const headers = new Headers({ 'X-Sig': 'z' });
    const verified = await verify('stripe', {
        ...delivery,
        headers,
        sent: { method: 'POST', url: 'https://a.example/' },
    });
    expect(verified).toEqual({
        scheme: 'stripe',
        proof: 'signed',
        id: 'acme:1',
        until: new Date('2026-01-01T00:05:00Z'),
        key: 'k',
        digest: 'ab',
    });
    await verify(
        { kind: 'body', header: 'h', prefix: 'p', hash: 'sha1', encoding: 'hex', more: 1 } as never,
        delivery,
    );
    await verify({ kind: 'stamped', header: 'h', prefix: 'p' } as never, {
        ...delivery,
        clock: new StoppedClock(new Date(Number.NaN)),
    });
    // A label is a stamped scheme's alone, and one beside a token is not handed over.
    await verify({ kind: 'token', header: 'h', label: 'v1' } as never, {
        ...delivery,
        clock: new StoppedClock(new Date(-1e15)),
    });
    await verify('github', { ...delivery, clock: new StoppedClock(new Date(1e15)) });
    // A tolerance and a bound are handed over as the package's own code takes them.
    await verify('stripe', { ...delivery, tolerance: 600.9, mostSignatures: 2 });
    await verify('stripe', { ...delivery, tolerance: -1, mostSignatures: 0 });
    await verify('stripe', { ...delivery, tolerance: 1e9, mostSignatures: 100 });
    await verify('stripe', { ...delivery, tolerance: -(2 ** 70), mostSignatures: -1.5 });
    await verify('stripe', { ...delivery, tolerance: 2 ** 70, mostSignatures: 2.9 });
    expect(asked.map(({ request }) => request)).toEqual([
        {
            vendor: 'stripe',
            headers: [['x-sig', 'z']],
            keys: [{ secret: 0, id: 'k' }],
            now: '2026-01-01T00:00:00.000Z',
            method: 'POST',
            url: 'https://a.example/',
        },
        {
            scheme: { kind: 'body', header: 'h', prefix: 'p', hash: 'sha1', encoding: 'hex' },
            headers: [['x', 'y']],
            keys: [{ secret: 0, id: 'k' }],
            now: '2026-01-01T00:00:00.000Z',
        },
        {
            scheme: { kind: 'stamped', header: 'h' },
            headers: [['x', 'y']],
            keys: [{ secret: 0, id: 'k' }],
            now: '-009999-01-02T01:59:59.000Z',
        },
        {
            scheme: { kind: 'token', header: 'h' },
            headers: [['x', 'y']],
            keys: [{ secret: 0, id: 'k' }],
            now: '-009999-01-02T01:59:59.000Z',
        },
        {
            vendor: 'github',
            headers: [['x', 'y']],
            keys: [{ secret: 0, id: 'k' }],
            now: '-009999-01-02T01:59:59.000Z',
        },
        ...[
            [600, 2],
            [0, 1],
            [1200, 16],
            [0, 1],
            [1200, 2],
        ].map(([tolerance, most]) => ({
            vendor: 'stripe',
            headers: [['x', 'y']],
            keys: [{ secret: 0, id: 'k' }],
            now: '2026-01-01T00:00:00.000Z',
            tolerance,
            most_signatures: most,
        })),
    ]);
    // Each key is handed beside the request, which names it by its place.
    expect(asked.map(({ secrets }) => secrets)).toEqual(Array.from({ length: 10 }, () => ['s']));
    expect(asked[0]?.body).toEqual(body);
    for (const edge of ['-009999-01-02T01:59:59.000Z', '9999-12-30T22:00:00.999Z']) {
        await verify('github', { ...delivery, clock: new StoppedClock(new Date(edge)) });
        expect(asked.at(-1)?.request).toMatchObject({ now: new Date(edge).toISOString() });
    }
});

test('what is not a delivery is refused as without the module', async () => {
    const { module, asked } = fake();
    await useWasm(module);
    await expect(verify('acme' as never, delivery)).rejects.toThrow(TypeError);
    await expect(verify('stripe', { ...delivery, body: 'a' as never })).rejects.toThrow(
        'the body of a delivery is verified as the bytes that were received',
    );
    for (const tolerance of [Number.NaN, Number.POSITIVE_INFINITY]) {
        await expect(verify('stripe', { ...delivery, tolerance })).rejects.toThrow(
            new TypeError('a tolerance is a number of seconds, and this is none'),
        );
    }
    for (const most of [Number.NaN, Number.NEGATIVE_INFINITY]) {
        await expect(verify('stripe', { ...delivery, mostSignatures: most })).rejects.toThrow(
            new TypeError('the most signatures is a number, and this is none'),
        );
    }
    expect(asked).toEqual([]);
});

test('a token is handed over with its keys and its issuers', async () => {
    const { module, asked } = fake({
        proof: 'presented',
        id: null,
        until: null,
        key: null,
        digest: null,
    });
    await useWasm(module);
    const token = {
        headers: [['authorization', 'Bearer t']] as [string, string][],
        clock: new StoppedClock(NOW),
        audience: 'a',
        email: 'e',
    };
    expect(await verifyToken({ ...token, jwks: { keys: [] }, issuers: ['i'] })).toEqual({
        scheme: 'openid',
        proof: 'presented',
        id: null,
        until: null,
        key: null,
        digest: null,
    });
    await verifyToken({ ...token, jwks: undefined });
    expect(asked.map(({ request }) => request)).toEqual([
        {
            headers: [['authorization', [{ secret: 0 }]]],
            jwks: { keys: [] },
            audience: 'a',
            email: 'e',
            issuers: ['i'],
            now: '2026-01-01T00:00:00.000Z',
        },
        {
            headers: [['authorization', [{ secret: 0 }]]],
            jwks: null,
            audience: 'a',
            email: 'e',
            now: '2026-01-01T00:00:00.000Z',
        },
    ]);
    // The token is a credential, handed beside the request.
    expect(asked.map(({ secrets }) => secrets)).toEqual([['Bearer t'], ['Bearer t']]);
});

test('an ID token is handed over with its keys and its rules, and read back', async () => {
    const proven = {
        proof: 'presented',
        id: 'openid:ab',
        until: '2026-01-01T00:06:00Z',
        key: null,
        digest: null,
    };
    const { module, asked } = fake(proven);
    await useWasm(module);
    const check = {
        token: Secret.of('t'),
        clock: new StoppedClock(NOW),
        issuers: ['i'],
        audiences: ['a'],
    };
    const token = await checkIdToken({
        ...check,
        jwks: { keys: [] },
        issuers: ['i', 'j'],
        audiences: ['a', 'b'],
        party: 'p',
        nonce: 'n',
        accessToken: Secret.of('an access token'),
        code: Secret.of('a code'),
        requireHashes: true,
        algorithms: ['Ed25519'],
        leeway: 0,
        maxAge: 600,
        lifetime: 3600,
        fewestRsaBits: 3072,
        profile: 'jwt',
        claims: { zz: 'z', repository: 'org/*' },
    });
    expect(token).toBeInstanceOf(IdToken);
    expect(token.issuer).toBe('i');
    expect(token.subject()).toBe('s');
    expect(token.claim('repository')).toBe('org/plugin');
    expect(token.claim('other')).toBeUndefined();
    expect(token.verified).toEqual({ ...proven, scheme: 'openid', until: new Date(proven.until) });
    await checkIdToken({
        ...check,
        jwks: undefined,
        clock: new StoppedClock(new Date(Number.NaN)),
    });
    expect(asked.map(({ request }) => request)).toEqual([
        {
            token: 0,
            jwks: { keys: [] },
            issuers: ['i', 'j'],
            audiences: ['a', 'b'],
            profile: 'jwt',
            party: 'p',
            nonce: 1,
            access_token: 2,
            code: 3,
            require_hashes: true,
            algorithms: ['EdDSA'],
            leeway: 0,
            max_age: 600,
            lifetime: 3600,
            fewest_rsa_bits: 3072,
            claims: { repository: 'org/*', zz: 'z' },
            now: '2026-01-01T00:00:00.000Z',
        },
        {
            token: 0,
            jwks: null,
            issuers: ['i'],
            audiences: ['a'],
            profile: 'id_token',
            require_hashes: false,
            algorithms: [
                'RS256',
                'RS384',
                'RS512',
                'PS256',
                'PS384',
                'PS512',
                'ES256',
                'ES384',
                'EdDSA',
            ],
            leeway: 60,
            fewest_rsa_bits: 2041,
            claims: {},
            now: '-009999-01-02T01:59:59.000Z',
        },
    ]);
    // The token and each value issued with it are handed beside the request, by their places.
    expect(asked.map(({ secrets }) => secrets)).toEqual([
        ['t', 'n', 'an access token', 'a code'],
        ['t'],
    ]);
    // The module's own delivery, which `once` hands back to it.
    const seen = { insert: () => Promise.resolve(true) };
    expect(await once(token.verified, seen, NOW)).toBe(token.verified);
    expect(asked.at(-1)).toEqual({ until: '2026-01-01T00:00:00.000Z' });
    // Rules that cannot be read are refused before the module is asked.
    const before = asked.length;
    await expect(checkIdToken({ ...check, jwks: null, issuers: [] })).rejects.toThrow(TypeError);
    expect(asked).toHaveLength(before);
});

test('a refusal of a time by the module names which, as the package does', async () => {
    for (const [detail, timing, said] of [
        [{ timing: 'no_issue' }, 'no_issue', 'says no time it was issued'],
        [{ timing: 'not_yet' }, 'not_yet', 'is not valid yet'],
        [{ timing: 'somewhen' }, 'expired', 'was signed too long ago, or has expired'],
        [{}, 'expired', 'was signed too long ago, or has expired'],
    ] as const) {
        // The module's words are its own, and the package says the detail in its own.
        const thrown = failed('outside_tolerance', 'in other words', detail);
        await useWasm(fake(undefined, thrown).module);
        const check = {
            token: Secret.of('t'),
            jwks: null,
            clock: new StoppedClock(NOW),
            issuers: ['i'],
            audiences: ['a'],
        };
        const error = await checkIdToken(check).catch((thrown: unknown) => thrown);
        expect(error).toBeInstanceOf(Refused);
        expect(error).toMatchObject({
            kind: 'outside_tolerance',
            timing,
            message: `the delivery's time is not accepted: it ${said}`,
        });
    }
});

test('an ID token is screened by the module with its rules and no keys', async () => {
    const { module, asked } = fake();
    await useWasm(module);
    const screen = {
        token: Secret.of('t'),
        clock: new StoppedClock(NOW),
        issuers: ['i'],
        audiences: ['a'],
    };
    expect(screenIdToken({ ...screen, fewestRsaBits: 2 ** 32, claims: { r: 'o/*' } })).toEqual({
        issuer: 'i',
        keyId: 'k',
    });
    expect(asked.map(({ request }) => request)).toEqual([
        {
            token: 0,
            issuers: ['i'],
            audiences: ['a'],
            profile: 'id_token',
            require_hashes: false,
            algorithms: [
                'RS256',
                'RS384',
                'RS512',
                'PS256',
                'PS384',
                'PS512',
                'ES256',
                'ES384',
                'EdDSA',
            ],
            leeway: 60,
            fewest_rsa_bits: 2 ** 32,
            claims: { r: 'o/*' },
            now: '2026-01-01T00:00:00.000Z',
        },
    ]);
    expect(asked.map(({ secrets }) => secrets)).toEqual([['t']]);
    // A token that names no key is read back with none.
    await useWasm(fake(undefined, undefined, 's', null).module);
    expect(screenIdToken(screen)).toEqual({ issuer: 'i', keyId: undefined });
    // A refusal is the package's, and rules that cannot be read are refused before it is asked.
    const thrown = failed('wrong_issuer', 'in other words');
    const refusing = fake(undefined, thrown);
    await useWasm(refusing.module);
    expect(() => screenIdToken(screen)).toThrow(new Refused('wrong_issuer'));
    expect(() => screenIdToken({ ...screen, issuers: [] })).toThrow(TypeError);
    expect(refusing.asked).toHaveLength(1);
    // Without a module, the package screens it with its own code.
    await useWasm(undefined);
    expect(() => screenIdToken(screen)).toThrow(Refused);
    expect(() => ownScreen(screen)).toThrow(new Refused('malformed', 'id_token'));
});

test('a token that names no one is read back with no subject', async () => {
    const proven = {
        proof: 'presented',
        id: 'openid:ab',
        until: '2026-01-01T00:06:00Z',
        key: null,
        digest: null,
    };
    const { module } = fake(proven, undefined, null);
    await useWasm(module);
    const check = {
        token: Secret.of('t'),
        jwks: null,
        clock: new StoppedClock(NOW),
        issuers: ['i'],
        audiences: ['a'],
    };
    expect((await checkIdToken(check)).subject()).toBeUndefined();
});

test('a refusal of an ID token by the module names the claim as the package does', async () => {
    const said = 'the token carries no accepted value of the claim repository';
    const thrown = failed('wrong_claim', 'in other words', { what: 'repository' });
    await useWasm(fake(undefined, thrown).module);
    const check = {
        token: Secret.of('t'),
        jwks: null,
        clock: new StoppedClock(NOW),
        issuers: ['i'],
        audiences: ['a'],
    };
    const error = await checkIdToken(check).catch((thrown: unknown) => thrown);
    expect(error).toBeInstanceOf(Refused);
    expect(error).toMatchObject({ kind: 'wrong_claim', message: said });
});

test('a refusal of the module is one of the package, in its words', async () => {
    const refused = async (failure: unknown) => {
        await useWasm(fake(undefined, failure).module);
        return verify('stripe', delivery).catch((error: unknown) => error);
    };
    for (const [what, kind, said] of [
        ['stripe-signature', 'missing', 'the delivery carries no stripe-signature'],
        ['a', 'repeated', 'the delivery carries a more than once'],
        ['b', 'malformed', "the delivery's b is not in its form"],
        [
            'the store\nis full',
            'unkept',
            'whether the delivery was accepted before could not be kept: the store\nis full',
        ],
        [undefined, 'wrong_signature', 'no key verifies the delivery'],
    ] as const) {
        // The module's words are its own, and the package says the detail in its own.
        const detail = what === undefined ? {} : { what };
        const error = await refused(failed(kind, 'in other words', detail));
        expect(error).toBeInstanceOf(Refused);
        expect(error).toMatchObject({ kind, message: said, timing: undefined });
    }
    const typed = await refused(
        failed('request', 'the request cannot be read, at line 1 column 2'),
    );
    expect(typed).toBeInstanceOf(TypeError);
    expect((typed as Error).message).toBe('the request cannot be read, at line 1 column 2');
    const broken = new RangeError('out of memory');
    expect(await refused(broken)).toBe(broken);
    expect(await refused(null)).toBeNull();
    expect(await refused(failed('other', 'x'))).toMatchObject({ kind: 'other' });
});

test('once hands the module its own delivery, and accepts any other itself', async () => {
    const { module, asked } = fake();
    await useWasm(module);
    const verified = await verify('stripe', delivery);
    const kept: [string, Date][] = [];
    const seen: Pick<Seen, 'insert'> = {
        insert: (id, until) => {
            kept.push([id, until]);
            return Promise.resolve(kept.length === 1);
        },
    };
    expect(await once(verified, seen, NOW)).toBe(verified);
    await expect(once(verified, seen, NOW)).rejects.toMatchObject({
        kind: 'replayed',
        name: 'Refused',
    });
    // What the store threw is said as the package's own code says it, which the module keeps none of.
    const failing = {
        insert: () => Promise.reject(new Error('redis://app:hunter2@cache is full')),
    };
    const unkept = await once(verified, failing, NOW).catch((error: unknown) => error);
    expect(unkept).toMatchObject({ kind: 'unkept', name: 'Refused' });
    expect((unkept as Error).message).toBe(
        'whether the delivery was accepted before could not be kept: Error: redis://[REDACTED]@cache is full',
    );
    asked.pop();
    await once(verified, seen, new Date(-1e15)).catch(() => undefined);
    await once(verified, seen, new Date(1e15)).catch(() => undefined);
    expect(asked.slice(1).map(({ until }) => until)).toEqual([
        '2026-01-01T00:00:00.000Z',
        '2026-01-01T00:00:00.000Z',
        '-009999-01-02T01:59:59.000Z',
        '9999-12-30T22:00:00.999Z',
    ]);
    // A delivery the module did not verify, such as one written out by hand, is the package's own.
    const own: Verified = {
        scheme: 'acme',
        proof: 'signed',
        id: 'acme:2',
        until: null,
        key: null,
        digest: null,
    };
    const before = asked.length;
    expect(await once(own, { insert: () => Promise.resolve(true) }, NOW)).toBe(own);
    expect(asked).toHaveLength(before);
    await useWasm(undefined);
    expect(await once(verified, { insert: () => Promise.resolve(true) }, NOW)).toBe(verified);
    expect(asked).toHaveLength(before);
});

test('release hands the module its own delivery, and releases any other itself', async () => {
    const { module, asked } = fake();
    await useWasm(module);
    const verified = await verify('stripe', delivery);
    const released: string[] = [];
    const seen = {
        release: (id: string) => {
            released.push(id);
            return Promise.resolve();
        },
    };
    await release(verified, seen);
    expect(released).toEqual(['acme:1']);
    expect(asked.at(-1)).toEqual({ released: true });
    // What the store threw is said as the package's own code says it, which the module keeps none of.
    const failing = {
        release: () => Promise.reject(new Error('redis://app:hunter2@cache is down')),
    };
    const unkept = await release(verified, failing).catch((error: unknown) => error);
    expect(unkept).toMatchObject({ kind: 'unkept', name: 'Refused' });
    expect((unkept as Error).message).toBe(
        'whether the delivery was accepted before could not be kept: Error: redis://[REDACTED]@cache is down',
    );
    // A module that fails on its own is the package's failure, in its words.
    await useWasm({
        ...module,
        release: () => Promise.reject(failed('request', 'the answer is not one')),
    });
    const again = await verify('stripe', delivery);
    await expect(release(again, seen)).rejects.toThrow(new TypeError('the answer is not one'));
    // A delivery the module did not verify, such as one written out by hand, is the package's own.
    const own: Verified = {
        scheme: 'acme',
        proof: 'signed',
        id: 'acme:2',
        until: null,
        key: null,
        digest: null,
    };
    const before = asked.length;
    await release(own, seen);
    await release({ ...own, id: null }, seen);
    await useWasm(undefined);
    await release(verified, seen);
    expect(released).toEqual(['acme:1', 'acme:2', 'acme:1']);
    expect(asked).toHaveLength(before);
});

test('a delivery is remembered until a time, through a module or not', async () => {
    const verified: Verified = {
        scheme: 'acme',
        proof: 'signed',
        id: 'acme:1',
        until: null,
        key: null,
        digest: null,
    };
    const seen = { insert: () => Promise.resolve(true) };
    const none = 'a delivery is remembered until a time, and this is none';
    await expect(once(verified, seen, new Date(Number.NaN))).rejects.toThrow(new TypeError(none));
    await useWasm(fake().module);
    await expect(once(verified, seen, new Date(Number.NaN))).rejects.toThrow(new TypeError(none));
});

test('a module that does not match is refused, and the last one given decides', async () => {
    const { module } = fake();
    const refused: unknown[] = [
        { ...module, versions: () => JSON.stringify({ webhook: '0.0.0-other' }) },
        { ...module, versions: () => JSON.stringify({ redact: VERSION }) },
        { ...module, versions: () => 'null' },
        { ...module, versions: () => '{' },
        { ...module, verify: undefined },
        { ...module, verifyToken: undefined },
        { ...module, once: undefined },
        { ...module, versions: undefined },
        Promise.reject(new Error('no such module')),
        null,
        'webhook',
    ];
    for (const given of refused) {
        expect(await useWasm(module)).toBe(true);
        expect(await useWasm(given)).toBe(false);
        // The package's own code, which refuses a delivery with no key without asking any module.
        await expect(verify('stripe', { ...delivery, keys: [] })).rejects.toMatchObject({
            kind: 'no_key',
        });
    }
});

test('a refusal says why, and the call made last decides whichever settles first', async () => {
    const { module, asked } = fake();
    expect(whyNot()).toBe('what was given is no module');
    const other = { ...module, versions: () => JSON.stringify({ webhook: '0.0.0-other' }) };
    expect(await useWasm(other)).toBe(false);
    expect(whyNot()).toBe(`the module carries webhook 0.0.0-other, and this package is ${VERSION}`);
    for (const name of ['verify', 'verifyToken', 'once']) {
        expect(await useWasm({ ...module, [name]: undefined })).toBe(false);
        expect(whyNot()).toBe(
            `the module exports no ${name}: it is not started, or was built without webhook`,
        );
    }
    let settle: (module: unknown) => void = () => undefined;
    const slow = new Promise((resolve) => {
        settle = resolve;
    });
    const [early, late] = [useWasm(slow), useWasm(module)];
    expect(await late).toBe(true);
    settle(undefined);
    expect(await early).toBe(false);
    expect(whyNot()).toBeUndefined();
    await verify('stripe', delivery);
    expect(asked).toHaveLength(1);
});

test('a module that verifies and does not check ID tokens is used for the one, and the package checks them', async () => {
    const { module, asked } = fake();
    const check = {
        token: Secret.of('t'),
        jwks: null,
        clock: new StoppedClock(NOW),
        issuers: ['i'],
        audiences: ['a'],
    };
    const own: unknown = await ownCheck(check).catch((error: unknown) => error);
    expect(own).toBeInstanceOf(Refused);
    const unchecking: readonly [unknown, string][] = [
        [
            {
                ...module,
                versions: () => JSON.stringify({ webhook: VERSION, 'webhook-sign': VERSION }),
            },
            'the module names no version of webhook-id-token',
        ],
        [
            { ...module, checkIdToken: undefined },
            'the module exports no checkIdToken: it is not started, or was built without webhook-id-token',
        ],
        [
            { ...module, screenIdToken: undefined },
            'the module exports no screenIdToken: it is not started, or was built without webhook-id-token',
        ],
        [
            { ...module, checkBotFramework: undefined },
            'the module exports no checkBotFramework: it is not started, or was built without webhook-id-token',
        ],
        [
            { ...module, botFrameworkEndorsement: undefined },
            'the module exports no botFrameworkEndorsement: it is not started, or was built without webhook-id-token',
        ],
        [
            {
                ...module,
                versions: () =>
                    JSON.stringify({ webhook: VERSION, 'webhook-id-token': '0.0.0-other' }),
            },
            `the module carries webhook-id-token 0.0.0-other, and this package is ${VERSION}`,
        ],
    ];
    for (const [given, why] of unchecking) {
        expect(await useWasm(given)).toBe(true);
        expect(whyNot()).toBeUndefined();
        expect(whyNotCheckingIdTokens()).toBe(why);
        expect(await checkIdToken(check).catch((error: unknown) => error)).toEqual(own);
    }
    // The check was never asked, and the verifier was.
    expect(asked).toEqual([]);
    await verify('stripe', delivery);
    expect(asked).toHaveLength(1);
    expect(await useWasm(module)).toBe(true);
    expect(whyNotCheckingIdTokens()).toBeUndefined();
    expect(await checkIdToken(check)).toBeInstanceOf(IdToken);
    expect(asked).toHaveLength(2);
    expect(await useWasm(undefined)).toBe(false);
    expect(whyNotCheckingIdTokens()).toBe('what was given is no module');
});

test('a Bot Framework delivery is handed over with its keys, its cloud and its bot, and read back', async () => {
    const proven = {
        proof: 'presented',
        id: 'openid:cd',
        until: '2026-01-01T00:10:00Z',
        key: null,
        digest: null,
    };
    const { module, asked } = fake(proven);
    await useWasm(module);
    const delivery = {
        headers: [['Authorization', 'Bearer t']] as [string, string][],
        clock: new StoppedClock(NOW),
        jwks: { keys: [{ kid: 'k', endorsements: ['webchat'] }] },
        channel: 'msteams',
        appId: 'b07f',
    };
    const token = await verifyBotFramework(delivery);
    expect(token).toBeInstanceOf(IdToken);
    expect(token.issuer).toBe('i');
    expect(token.subject()).toBeUndefined();
    expect(token.claim('serviceurl')).toBe('https://s.example/');
    expect(token.verified).toEqual({ ...proven, scheme: 'openid', until: new Date(proven.until) });
    await verifyBotFramework({ ...delivery, jwks: undefined, cloud: 'us_government' });
    // The module reads the whole set, and keeps the keys endorsed for the channel itself.
    expect(asked.map(({ request }) => request)).toEqual([
        {
            headers: [['Authorization', [{ secret: 0 }]]],
            jwks: { keys: [{ kid: 'k', endorsements: ['webchat'] }] },
            cloud: 'public',
            app_id: 'b07f',
            channel: 'msteams',
            now: '2026-01-01T00:00:00.000Z',
        },
        {
            headers: [['Authorization', [{ secret: 0 }]]],
            jwks: null,
            cloud: 'us_government',
            app_id: 'b07f',
            channel: 'msteams',
            now: '2026-01-01T00:00:00.000Z',
        },
    ]);
    expect(asked.map(({ secrets }) => secrets)).toEqual([['Bearer t'], ['Bearer t']]);
    // A cloud that is none is refused before the module is asked.
    const cloud = 'moon' as 'public';
    await expect(verifyBotFramework({ ...delivery, cloud })).rejects.toThrow(TypeError);
    expect(asked).toHaveLength(2);
});

test("a key set's endorsement is handed over with its channel, and read back", async () => {
    const { module, asked } = fake();
    await useWasm(module);
    const jwks = { keys: [{ kid: 'a', endorsements: ['msteams'] }] };
    const answered = botFrameworkEndorsement(jwks, 'msteams');
    expect(answered).toBeInstanceOf(BotFrameworkEndorsement);
    expect(answered).toEqual(new BotFrameworkEndorsement(['a', null], ['b']));
    expect(answered.passesOver('b')).toBe(true);
    expect(answered.passesOver('a')).toBe(false);
    botFrameworkEndorsement(undefined, 'skype');
    expect(asked.map(({ request }) => request)).toEqual([
        { jwks, channel: 'msteams' },
        { jwks: null, channel: 'skype' },
    ]);
    const refusing = fake(undefined, failed('unusable_key', 'the key cannot be used'));
    await useWasm(refusing.module);
    expect(() => botFrameworkEndorsement(jwks, 'msteams')).toThrow(
        expect.objectContaining({ kind: 'unusable_key', name: 'Refused' }),
    );
    // Without the module, the package answers on its own.
    await useWasm(undefined);
    expect(botFrameworkEndorsement(jwks, 'msteams')).toEqual(ownEndorsement(jwks, 'msteams'));
    expect(() => botFrameworkEndorsement(null, 'msteams')).toThrow(
        expect.objectContaining({ kind: 'unusable_key', name: 'Refused' }),
    );
});

test('a delivery to sign is handed over as the module reads it, and its headers read back', async () => {
    const { module, asked } = fake();
    expect(await useWasm(module)).toBe(true);
    const sent = { method: 'POST', url: 'https://hooks.example/a?b=1' };
    const shared = { secret: Secret.of('k'), id: 'k1' };
    expect(await sign('twilio', shared, { body, at: NOW, id: 'msg_1', sent })).toEqual([
        ['x-signature', 'v1=00'],
    ]);
    const pem = new PrivateKey(Secret.of(PRIVATE_PEM));
    const scheme = { kind: 'stamped', header: 'x-sig', label: 'sha256' } as const;
    await sign(scheme, pem, { body, at: new Date(Number.NaN) });
    expect(asked).toEqual([
        {
            request: {
                vendor: 'twilio',
                key: { secret: 0, id: 'k1' },
                at: '2026-01-01T00:00:00.000Z',
                id: 'msg_1',
                method: 'POST',
                url: 'https://hooks.example/a?b=1',
            },
            // The key is handed beside the request, which names it by its place.
            secrets: ['k'],
            body,
        },
        {
            request: {
                scheme: { kind: 'stamped', header: 'x-sig', label: 'sha256' },
                key: { pem: 0 },
                at: '-009999-01-02T01:59:59.000Z',
            },
            secrets: [PRIVATE_PEM],
            body,
        },
    ]);
    await expect(sign('acme' as 'github', shared, { body, at: NOW })).rejects.toThrow(TypeError);
    await expect(
        sign('github', shared, { body: 'a' as unknown as Uint8Array, at: NOW }),
    ).rejects.toThrow(TypeError);
    expect(asked).toHaveLength(2);
});

test('a module that verifies and does not sign is used for the one, and the package signs', async () => {
    const { module, asked } = fake();
    const shared = { secret: Secret.of('k') };
    const own = await ownSign('stripe', shared, { body, at: NOW });
    const unsigning: readonly [unknown, string][] = [
        [
            { ...module, versions: () => JSON.stringify({ webhook: VERSION }) },
            'the module names no version of webhook-sign',
        ],
        [
            { ...module, sign: undefined },
            'the module exports no sign: it is not started, or was built without webhook-sign',
        ],
        [
            {
                ...module,
                versions: () => JSON.stringify({ webhook: VERSION, 'webhook-sign': '0.0.0-other' }),
            },
            `the module carries webhook-sign 0.0.0-other, and this package is ${VERSION}`,
        ],
    ];
    for (const [given, why] of unsigning) {
        expect(await useWasm(given)).toBe(true);
        expect(whyNot()).toBeUndefined();
        expect(whyNotSigning()).toBe(why);
        expect(await sign('stripe', shared, { body, at: NOW })).toEqual(own);
    }
    // The signer was never asked, and the verifier was.
    expect(asked).toEqual([]);
    await verify('stripe', delivery);
    expect(asked).toHaveLength(1);
    expect(await useWasm(module)).toBe(true);
    expect(whyNotSigning()).toBeUndefined();
    expect(await sign('stripe', shared, { body, at: NOW })).toEqual([['x-signature', 'v1=00']]);
    expect(await useWasm(undefined)).toBe(false);
    expect(whyNotSigning()).toBe('what was given is no module');
});

test('a refusal to sign of the module is one of the package', async () => {
    for (const [thrown, expected] of [
        [
            failed('label', 'the scheme names its signatures by a label no delivery can carry'),
            Unsigned,
        ],
        [failed('request', 'the request cannot be read'), TypeError],
        [failed('acme', 'what nobody knows'), Error],
        [new Error('no kind'), Error],
    ] as const) {
        const { module } = fake(undefined, thrown);
        expect(await useWasm(module)).toBe(true);
        const caught: unknown = await sign(
            'github',
            { secret: Secret.of('k') },
            { body, at: NOW },
        ).catch((error: unknown) => error);
        expect(caught).toBeInstanceOf(expected);
    }
    const { module } = fake(undefined, failed('no_id', 'the scheme signs an id'));
    expect(await useWasm(module)).toBe(true);
    await expect(
        sign('standard_webhooks', { secret: Secret.of('k') }, { body, at: NOW }),
    ).rejects.toMatchObject({ kind: 'no_id', message: new Unsigned('no_id').message });
});
