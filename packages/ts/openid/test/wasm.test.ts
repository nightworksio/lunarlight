// What the package hands a module, and how it reads the answers, with a module of its own making that
// records each request and answers what it is told to.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Fault } from '@nightworksio/lunarlight-handoff';
import { Secret } from '@nightworksio/lunarlight-secret';
import { afterEach, expect, test } from 'vitest';

import { IdToken, Refused, checkIdToken, screenIdToken, useWasm, whyNot } from '../src/index.ts';
import { checkIdToken as ownCheck, screenIdToken as ownScreen } from '../src/rules.ts';
import { VERSION, tokenOf } from '../src/wasm.ts';

afterEach(async () => {
    await useWasm(undefined);
});

interface Asked {
    readonly request: unknown;
    readonly secrets: readonly string[];
}

/**
 * A module that records what it is asked, and answers a token whose subject is `subject` and whose
 * key is `keyId`, or throws `failure`.
 */
function fake(failure?: unknown, subject: string | null = 's', keyId: string | null = 'k') {
    const asked: Asked[] = [];
    const answer = () => {
        if (failure !== undefined) {
            throw failure as Error;
        }
    };
    const module = {
        versions: () => JSON.stringify({ openid: VERSION }),
        openidCheck: (request: string, secrets: string[]) => {
            asked.push({ request: JSON.parse(request), secrets });
            answer();
            return {
                said: () => JSON.stringify({ issuer: 'i', subject }),
                claim: (name: string) => (name === 'repository' ? 'org/plugin' : undefined),
                id: () => 'openid:ab',
                until: () => '2026-01-01T00:06:00Z',
            };
        },
        openidScreen: (request: string, secrets: string[]) => {
            asked.push({ request: JSON.parse(request), secrets });
            answer();
            return JSON.stringify({ issuer: 'i', key_id: keyId });
        },
    };
    return { module, asked };
}

const failed = (kind: string, message: string, detail: Record<string, string> = {}) =>
    Object.assign(new Error(message), { kind, detail });
const NOW = new Date('2026-01-01T00:00:00Z');
const check = {
    token: Secret.of('t'),
    jwks: null,
    clock: new StoppedClock(NOW),
    issuers: ['i'],
    audiences: ['a'],
};
const EVERY = ['RS256', 'RS384', 'RS512', 'PS256', 'PS384', 'PS512', 'ES256', 'ES384', 'EdDSA'];

test('the version is the one of the package', () => {
    const manifest = JSON.parse(
        readFileSync(join(import.meta.dirname, '../package.json'), 'utf8'),
    ) as { version: string };
    expect(VERSION).toBe(manifest.version);
});

test('an ID token is handed over with its keys and its rules, and read back', async () => {
    const { module, asked } = fake();
    expect(await useWasm(module)).toBe(true);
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
    expect(token.id).toBe('openid:ab');
    expect(token.until).toEqual(new Date('2026-01-01T00:06:00Z'));
    await checkIdToken({
        ...check,
        jwks: undefined,
        clock: { now: () => new Date(Number.NaN) },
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
            algorithms: EVERY,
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
    // Rules that cannot be read are refused before the module is asked.
    await expect(checkIdToken({ ...check, issuers: [] })).rejects.toThrow(TypeError);
    expect(asked).toHaveLength(2);
});

test('a token the module checked is the package’s own, and one that names no one has no subject', () => {
    const answered = (subject: string | null) =>
        tokenOf(fake().module, {
            said: () => JSON.stringify({ issuer: 'i', subject }),
            claim: (name) => (name === 'a' ? 'b' : undefined),
            id: () => 'openid:cd',
            // The last instant there is, as the module writes it, to the nanosecond.
            until: () => '9999-12-30T22:00:00.999999999Z',
        });
    const token = answered(null);
    expect(token).toBeInstanceOf(IdToken);
    expect(token.subject()).toBeUndefined();
    expect(token.claim('a')).toBe('b');
    expect(token.claim('c')).toBeUndefined();
    expect(token.id).toBe('openid:cd');
    expect(token.until).toEqual(new Date('9999-12-30T22:00:00.999Z'));
    expect(answered('s').subject()).toBe('s');
});

test('a refusal of a time by the module names which, as the package does', async () => {
    for (const [detail, timing, said] of [
        [{ timing: 'no_issue' }, 'no_issue', 'says no time it was issued'],
        [{ timing: 'not_yet' }, 'not_yet', 'is not valid yet'],
        [{ timing: 'somewhen' }, 'expired', 'has expired'],
        [{}, 'expired', 'has expired'],
    ] as const) {
        // The module's words are its own, and the package says the detail in its own.
        await useWasm(fake(failed('outside_tolerance', 'in other words', detail)).module);
        const error = await checkIdToken(check).catch((thrown: unknown) => thrown);
        expect(error).toBeInstanceOf(Refused);
        expect(error).toMatchObject({
            kind: 'outside_tolerance',
            timing,
            what: undefined,
            message: `the token's time is not accepted: it ${said}`,
        });
    }
});

test('a refusal of the module names what it is about as the package does', async () => {
    for (const [kind, what, said] of [
        [
            'wrong_claim',
            'repository',
            'the token carries no accepted value of the claim repository',
        ],
        ['malformed', 'id_token', 'the id_token is not in its form'],
        ['wrong_issuer', undefined, 'the token was issued by someone else'],
    ] as const) {
        const detail = what === undefined ? {} : { what };
        await useWasm(fake(failed(kind, 'in other words', detail)).module);
        const error = await checkIdToken(check).catch((thrown: unknown) => thrown);
        expect(error).toBeInstanceOf(Refused);
        expect(error).toMatchObject({ kind, what, message: said, timing: undefined });
    }
    // What is none of the package's refusals is what the module threw, or the handoff's.
    await useWasm(fake(failed('request', 'the request cannot be read')).module);
    await expect(checkIdToken(check)).rejects.toThrow(new TypeError('the request cannot be read'));
    await useWasm(fake(failed('replayed', 'the delivery was accepted before')).module);
    const other = await checkIdToken(check).catch((thrown: unknown) => thrown);
    expect(other).not.toBeInstanceOf(Refused);
    expect(other).toMatchObject({ kind: 'replayed' });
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
    expect(asked).toEqual([
        {
            request: {
                token: 0,
                issuers: ['i'],
                audiences: ['a'],
                profile: 'id_token',
                require_hashes: false,
                algorithms: EVERY,
                leeway: 60,
                fewest_rsa_bits: 2 ** 32,
                claims: { r: 'o/*' },
                now: '2026-01-01T00:00:00.000Z',
            },
            secrets: ['t'],
        },
    ]);
    // A token that names no key is read back with none.
    await useWasm(fake(undefined, 's', null).module);
    expect(screenIdToken(screen)).toEqual({ issuer: 'i', keyId: undefined });
    // A refusal is the package's, and rules that cannot be read are refused before it is asked.
    const refusing = fake(failed('wrong_issuer', 'in other words'));
    await useWasm(refusing.module);
    expect(() => screenIdToken(screen)).toThrow(new Refused('wrong_issuer'));
    expect(() => screenIdToken({ ...screen, issuers: [] })).toThrow(TypeError);
    expect(refusing.asked).toHaveLength(1);
    // Without a module, the package screens it with its own code.
    await useWasm(undefined);
    expect(() => screenIdToken(screen)).toThrow(new Refused('malformed', 'id_token'));
    expect(() => ownScreen(screen)).toThrow(new Refused('malformed', 'id_token'));
});

test('a module that does not match is refused, says why, and the package checks a token itself', async () => {
    const { module, asked } = fake();
    const own: unknown = await ownCheck(check).catch((error: unknown) => error);
    expect(own).toBeInstanceOf(Refused);
    expect(whyNot()).toBe('what was given is no module');
    for (const [given, why] of [
        [
            { ...module, versions: () => JSON.stringify({ openid: '0.0.0-other' }) },
            `the module carries openid 0.0.0-other, and this package is ${VERSION}`,
        ],
        [
            { ...module, versions: () => JSON.stringify({ webhook: VERSION }) },
            'the module names no version of openid',
        ],
        [
            { ...module, openidCheck: undefined },
            'the module exports no openidCheck: it is not started, or was built without openid',
        ],
        [
            { ...module, openidScreen: undefined },
            'the module exports no openidScreen: it is not started, or was built without openid',
        ],
        [null, 'what was given is no module'],
    ] as const) {
        expect(await useWasm(module)).toBe(true);
        expect(await useWasm(given)).toBe(false);
        expect(whyNot()).toBe(why);
        expect(await checkIdToken(check).catch((error: unknown) => error)).toEqual(own);
    }
    expect(asked).toEqual([]);
    expect(await useWasm(module)).toBe(true);
    expect(whyNot()).toBeUndefined();
    expect(await checkIdToken(check)).toBeInstanceOf(IdToken);
    expect(asked).toHaveLength(1);
});

test('a module that broke off answers nothing more, and neither does a token it checked', async () => {
    const { module, asked } = fake();
    let trapping = false;
    await useWasm({
        ...module,
        openidScreen: (request: string, secrets: string[]) => {
            if (trapping) {
                throw Object.assign(new Error('unreachable'), { name: 'RuntimeError' });
            }
            return module.openidScreen(request, secrets);
        },
    });
    const token = await checkIdToken(check);
    expect(token.claim('repository')).toBe('org/plugin');
    expect(screenIdToken(check).issuer).toBe('i');
    trapping = true;
    expect(() => screenIdToken(check)).toThrow(Fault);
    await expect(checkIdToken(check)).rejects.toThrow(Fault);
    expect(() => token.claim('repository')).toThrow(Fault);
    expect(asked).toHaveLength(2);
    expect(whyNot()).toContain('the module broke off');
});
