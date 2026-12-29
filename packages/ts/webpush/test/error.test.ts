// Each refusal says what is wrong as the crate says it, and explains itself.
import { AgreementPublicKey, CryptoError, KeyError } from '@nightworksio/lunarlight-crypto';
import { codes } from '@nightworksio/lunarlight-problem';
import { expect, test } from 'vitest';

import { KINDS, WebPushError, says } from '../src/index.ts';

test('each kind has its name and says what is wrong', () => {
    const cases = [
        ['endpoint', '2048 bytes'],
        ['service', 'push service'],
        ['subscription', '4096 bytes'],
        ['keys', 'p256dh or auth'],
        ['topic', '1 to 32'],
        ['ttl', '2147483648 seconds'],
        ['too_long', '3993 bytes'],
        ['lifetime', '24 hours'],
        ['sealing', 'sealed'],
        ['signing', 'signed'],
    ] as const;
    expect(KINDS).toEqual(cases.map(([kind]) => kind));
    for (const [kind, said] of cases) {
        const error = new WebPushError(kind);
        expect([error.kind, error.name, error.key, error.crypto, error.cause]).toEqual([
            kind,
            'WebPushError',
            undefined,
            undefined,
            undefined,
        ]);
        expect(error.message).toBe(says(kind));
        expect(error.said.id).toBe(`webpush.kind.${kind}`);
        expect(error.message).toContain(said);
    }
});

test('a refusal of a key or a port says its own reason', () => {
    const thrown = ((): unknown => {
        try {
            AgreementPublicKey.of(new Uint8Array([4, 4, 4]));
        } catch (error) {
            return error;
        }
        return undefined;
    })();
    expect(thrown).toBeInstanceOf(KeyError);
    const key = thrown as KeyError;
    const keys = new WebPushError('keys', { key });
    expect([keys.key, keys.cause, keys.message]).toEqual([
        key,
        key,
        `${says('keys')}: ${key.message}`,
    ]);
    expect(keys.said.id).toBe('said.joined.because');
    const refused = new CryptoError('refused');
    const signing = new WebPushError('signing', { crypto: refused });
    expect([signing.crypto, signing.cause, signing.message]).toEqual([
        refused,
        refused,
        `${says('signing')}: ${refused.message}`,
    ]);
});

test('each refusal says what happened and what to do', () => {
    const { UNPUSHED: code } = codes('https://acme.example/errors', {
        UNPUSHED: { code: 'ACME-1', status: 422, title: 'Not pushed', docs: 'Push again.' },
    });
    const todo = {
        endpoint: 'subscribe again',
        service: "Apple's push service",
        subscription: 'toJSON()',
        keys: 'p256dh and auth',
        topic: '1 to 32',
        ttl: '2147483648',
        too_long: 'less padding',
        lifetime: '24 hours',
        sealing: 'random bytes',
        signing: 'public half',
    } as const;
    for (const kind of KINDS) {
        const error = new WebPushError(kind);
        const problem = error.explain(code);
        expect(problem.code).toBe(code);
        expect(problem.means).toBe('Nothing was sent to the push service.');
        expect(problem.what).not.toBe('');
        expect(problem.todo).toContain(todo[kind]);
        expect(problem.detail).toBe(error.message);
        expect(problem.said?.means.id).toBe('webpush.explained.unsent');
    }
});
