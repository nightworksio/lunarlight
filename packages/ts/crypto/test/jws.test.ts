import { utf8 } from '@nightworksio/lunarlight-shared';
import { describe, expect, test, vi } from 'vitest';

import {
    type Algorithm,
    Compact,
    CryptoError,
    type Jwk,
    JwkSet,
    JwsError,
    KeyError,
    Limits,
    MOST_COMPACT_BYTES,
    MOST_SIGNATURE_BYTES,
    PublicKey,
    SharedKey,
    compact,
    sign,
    signingInput,
} from '../src/index.ts';
import { base64url } from '@nightworksio/lunarlight-encoding';

/** The shared key of RFC 7515, appendix A.1. */
const K = 'AyM1SysPpbyDfgZld3umj1qzKObwVMkoqQ-EstJQLr_T-1qS0gZH75aKtMN3Yj0iPS4hcgUuTwjAzZr1Z9CAow';
/** The Ed25519 key of RFC 8037, appendix A. */
const X = '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo';

function token(header: string, payload: string, signature: Uint8Array): string {
    return compact(signingInput(utf8(header), utf8(payload)), signature);
}

function set(...keys: readonly unknown[]): JwkSet {
    return JwkSet.read(JSON.stringify({ keys }));
}

/** The one key `keys` holds. */
function only(keys: JwkSet): Jwk {
    const key = keys.only();
    if (key === undefined) {
        throw new TypeError('the set holds one key');
    }
    return key;
}

const OCT = { kty: 'oct', k: K };
const HS: Algorithm = 'HmacSha256';

/** A verifier that holds a signature of `good`, and refuses Ed25519. */
function fake(
    algorithm: Algorithm,
    key: SharedKey | PublicKey,
    message: Uint8Array,
    signature: Uint8Array,
): Promise<boolean> {
    if (algorithm === 'Ed25519') {
        return Promise.reject(new CryptoError('unsupported', undefined, algorithm));
    }
    expect(key).toBeInstanceOf(SharedKey);
    return Promise.resolve(
        new TextDecoder().decode(signature) === 'good' &&
            new TextDecoder().decode(message).endsWith('.e30'),
    );
}

describe('a JWK set', () => {
    test('passes over a member it cannot read and knows it by its id', () => {
        const read = set(
            { kty: 'OKP', crv: 'X25519', x: X, kid: 'agree' },
            7,
            { kty: 'OKP', crv: 'Ed25519', x: X, kid: 'a' },
            { kty: 'OKP', crv: 'Ed25519', x: X, kid: 'a', use: 'enc' },
            { kty: 'OKP', crv: 'Ed448', x: X, kid: 5 },
        );
        expect([read.keys().length, read.skipped()]).toEqual([2, 3]);
        expect(read.find('a')?.usage()).toBeUndefined();
        expect(read.find('agree')).toBeUndefined();
        expect([read.skips('agree'), read.skips('a'), read.skips('5')]).toEqual([
            true,
            false,
            false,
        ]);
        expect(read.only()).toBeUndefined();
        expect(String(read)).toBe('JwkSet { keys: 2, skipped: 3 }');
        expect(set(OCT).only()?.kind()).toBe('shared');
        expect(set().only()).toBeUndefined();
    });

    test('is an object with a list of keys within its limits', () => {
        for (const text of ['[]', '{}', '{"keys":{}}', 'nope', '{"keys":null}', '￿']) {
            expect(() => JwkSet.read(text)).toThrow(KeyError);
        }
        const three = JSON.stringify({ keys: [OCT, OCT, OCT] });
        expect(JwkSet.read(utf8(three)).keys()).toHaveLength(3);
        const limits = new Limits().bytes(three.length);
        expect(() => JwkSet.read(three, limits.keys(2))).toThrow(
            expect.objectContaining({ kind: 'too_large' }),
        );
        expect(() => JwkSet.read(three, limits.bytes(three.length - 1))).toThrow(
            expect.objectContaining({ kind: 'too_large' }),
        );
        expect(JwkSet.read(three, limits.keys(3)).keys()).toHaveLength(3);
    });

    test('its limits are 256 KiB and 64 keys, each set by a method named after it', () => {
        const limits = new Limits();
        expect([limits.mostBytes(), limits.mostKeys()]).toEqual([256 * 1024, 64]);
        const set = limits.keys(2).bytes(3);
        expect([set.mostBytes(), set.mostKeys()]).toEqual([3, 2]);
        for (const bound of [-1, 0.5, Number.NaN]) {
            expect(() => limits.bytes(bound)).toThrow(
                new RangeError(`a limit is a count, not ${String(bound)}`),
            );
            expect(() => limits.keys(bound)).toThrow(RangeError);
        }
    });
});

describe('a token', () => {
    test('is written in base64url and signed through the signer as a secret', async () => {
        const input = signingInput(utf8('{"alg":"HS256"}'), Uint8Array.of(0xfb, 0xff));
        expect(input).toBe('eyJhbGciOiJIUzI1NiJ9.-_8');
        expect(compact(input, Uint8Array.of(0xfa))).toBe('eyJhbGciOiJIUzI1NiJ9.-_8.-g');
        const key = set(OCT).only()?.signing();
        if (key === undefined) {
            throw new TypeError('the key signs');
        }
        const signed = await sign(
            (algorithm, given, message) => {
                expect([algorithm, given]).toEqual([HS, key]);
                return Promise.resolve(Uint8Array.from([...utf8('signed:'), ...message]));
            },
            HS,
            key,
            utf8('{}'),
            utf8('{}'),
        );
        expect(signed.expose()).toBe(`e30.e30.${base64url(utf8('signed:e30.e30'))}`);
        expect(String(signed)).not.toContain('e30');
    });

    test('is read into its parts', () => {
        const written = token('{"alg":"HS256","kid":"one"}', '{"sub":"someone"}', utf8('good'));
        const read = Compact.read(written);
        expect(read.signingInput()).toBe(written.slice(0, written.lastIndexOf('.')));
        expect(new TextDecoder().decode(read.payload())).toBe('{"sub":"someone"}');
        expect(new TextDecoder().decode(read.signature())).toBe('good');
        read.payload().fill(0);
        read.signature().fill(0);
        expect(new TextDecoder().decode(read.payload())).toBe('{"sub":"someone"}');
        expect(new TextDecoder().decode(read.signature())).toBe('good');
        expect([read.keyId(), read.member('alg'), read.member('nope')]).toEqual([
            'one',
            'HS256',
            undefined,
        ]);
        expect(String(read)).toBe('Compact { alg: HS256, kid: one }');
        expect(JSON.stringify(read)).toBe('{"alg":"HS256","kid":"one"}');
        const bare = Compact.read(token('{"alg":7}', '{}', new Uint8Array()));
        expect([bare.keyId(), String(bare), JSON.stringify(bare)]).toEqual([
            undefined,
            'Compact { alg: -, kid: - }',
            '{"alg":null,"kid":null}',
        ]);
    });

    test('says what it claims of itself, unverified, where it is signed', () => {
        const claims = (written: string) => Compact.read(written).unverifiedClaims();
        expect(claims(token('{"alg":"none"}', '{"aud":"x","n":1}', utf8('s')))).toEqual({
            aud: 'x',
            n: 1,
        });
        for (const [payload, signature] of [
            ['{"aud":"x"}', ''],
            ['{"aud":"x","aud":"x"}', 's'],
            ['{"act":[{"sub":"a","sub":"b"}]}', 's'],
            ['["x"]', 's'],
            ['1', 's'],
            ['{', 's'],
            ['', 's'],
        ] as const) {
            const written = token('{"alg":"HS256"}', payload, utf8(signature));
            expect(() => claims(written), written).toThrow(
                expect.objectContaining({ kind: 'malformed', name: 'JwsError' }),
            );
        }
    });

    test('out of its form is malformed', () => {
        const good = token('{"alg":"HS256"}', '{}', utf8('good'));
        for (const written of [
            '',
            'e30',
            'e30.e30',
            'e30.e30.e30.e30',
            'e30=.e30.Z29vZA',
            'e30.e30=.Z29vZA',
            'e30.e30.Z29vZA=',
            'e31.e30.Z29vZA',
            'W10.e30.Z29vZA',
            'bm9wZQ.e30.Z29vZA',
            token('{"alg":"HS256","kid":1}', '{}', utf8('good')),
            token('{"alg":"HS256","kid":null}', '{}', utf8('good')),
        ]) {
            expect(() => Compact.read(written), written).toThrow(
                expect.objectContaining({ kind: 'malformed', name: 'JwsError' }),
            );
        }
        expect(Compact.read(good, good.length).payload()).toHaveLength(2);
        expect(() => Compact.read(good, good.length - 1)).toThrow(JwsError);
        const long = token('{"alg":"HS256"}', '7'.repeat(MOST_COMPACT_BYTES), new Uint8Array());
        expect(() => Compact.read(long)).toThrow(JwsError);
        // A token of millions of dots is refused by its length, before it is cut into parts.
        const split = vi.spyOn(String.prototype, 'split');
        try {
            expect(() => Compact.read('.'.repeat(20 * 1024 * 1024))).toThrow(JwsError);
            expect(split).not.toHaveBeenCalled();
        } finally {
            split.mockRestore();
        }
    });

    test('names an algorithm that is accepted and nothing critical', () => {
        const accepted: Algorithm[] = ['RsaPkcs1Sha256', 'Ed25519'];
        const named = (header: string) => Compact.read(token(header, '{}', new Uint8Array()));
        expect(named('{"alg":"RS256"}').algorithm(accepted)).toBe('RsaPkcs1Sha256');
        expect(named('{"alg":"Ed25519"}').algorithm(accepted)).toBe('Ed25519');
        for (const header of ['{"alg":"HS256"}', '{"alg":"none"}', '{"alg":7}', '{}']) {
            expect(() => named(header).algorithm(accepted), header).toThrow(
                expect.objectContaining({ kind: 'algorithm' }),
            );
        }
        // Asked first, so an extension is told whatever the algorithm is.
        for (const header of [
            '{"alg":"RS256","crit":[]}',
            '{"alg":"RS256","crit":["exp"],"exp":1}',
            '{"alg":"HS256","crit":["b64"]}',
        ]) {
            expect(() => named(header).algorithm(accepted), header).toThrow(
                expect.objectContaining({ kind: 'critical' }),
            );
        }
    });

    test('takes the key it names, or the only one, which fits its algorithm', () => {
        const read = (header: string) => Compact.read(token(header, '{}', new Uint8Array()));
        const one = set({ ...OCT, kid: 'one' }, { kty: 'OKP', crv: 'X25519', x: X, kid: 'gone' });
        const kind = (header: string, keys: JwkSet, algorithm: Algorithm = HS) => {
            try {
                return read(header).key(keys, algorithm).id();
            } catch (error) {
                return (error as JwsError).kind;
            }
        };
        expect(kind('{"kid":"one"}', one)).toBe('one');
        expect(kind('{}', one)).toBe('one');
        expect(kind('{"kid":"other"}', one)).toBe('unknown_key');
        expect(kind('{"kid":"gone"}', one)).toBe('unusable_key');
        expect(kind('{"kid":"one"}', one, 'RsaPkcs1Sha256')).toBe('unfit_key');
        expect(kind('{}', set(OCT, { kty: 'OKP', crv: 'Ed25519', x: X }))).toBe('unknown_key');
        expect(kind('{}', set({ ...OCT, use: 'enc' }))).toBe('unfit_key');
    });

    test('is checked through the verifier handed over', async () => {
        const key = only(set(OCT));
        const ed = only(set({ kty: 'OKP', crv: 'Ed25519', x: X }));
        const read = (signature: Uint8Array) =>
            Compact.read(token('{"alg":"HS256"}', '{}', signature));
        const why = async (check: Promise<void>) => {
            try {
                await check;
                return 'ok';
            } catch (error) {
                return (error as JwsError).kind;
            }
        };
        expect(await why(read(utf8('good')).verify(fake, HS, key))).toBe('ok');
        expect(await why(read(utf8('bad')).verify(fake, HS, key))).toBe('wrong_signature');
        expect(await why(read(utf8('good')).verify(fake, 'Ed25519', key))).toBe('unfit_key');
        expect(await why(read(utf8('good')).verify(fake, 'Ed25519', ed))).toBe('unusable_key');
        const longest = new Uint8Array(MOST_SIGNATURE_BYTES);
        expect(await why(read(longest).verify(fake, HS, key))).toBe('wrong_signature');
        const longer = new Uint8Array(MOST_SIGNATURE_BYTES + 1);
        expect(await why(read(longer).verify(fake, HS, key))).toBe('malformed');
    });

    test('each refusal has a name and a sentence', () => {
        for (const kind of [
            'malformed',
            'algorithm',
            'critical',
            'unknown_key',
            'unfit_key',
            'unusable_key',
            'wrong_signature',
        ] as const) {
            const error = new JwsError(kind);
            expect([error.kind, error.name]).toEqual([kind, 'JwsError']);
            expect(error.message.startsWith('the ')).toBe(true);
            expect(error.said.id).toBe(`crypto.jws.${kind}`);
        }
    });
});
