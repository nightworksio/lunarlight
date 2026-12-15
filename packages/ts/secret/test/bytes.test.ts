import { format, inspect } from 'node:util';

import { expect, test } from 'vitest';

import { HoldsSecret, REDACTED, SecretBytes } from '../src/index.ts';

const VALUE = 'specimen-value-1234';
const BYTES = new TextEncoder().encode(VALUE);

/** A key made from a secret's bytes, as the `crypto` package makes one. */
class Key extends HoldsSecret {
    static of(secret: SecretBytes): Key {
        return new Key(secret);
    }

    exposeBytes(): Uint8Array {
        return this.exposeSecret().expose();
    }
}

test('secret bytes show their name and never their bytes', () => {
    const secret = SecretBytes.named('SIGNING_KEY', BYTES);
    expect(secret.name).toBe('SIGNING_KEY');
    expect(secret.expose()).toEqual(BYTES);
    expect([secret.redacted(), String(secret), JSON.stringify(secret)]).toEqual([
        '[REDACTED:SIGNING_KEY]',
        '[REDACTED:SIGNING_KEY]',
        '"[REDACTED:SIGNING_KEY]"',
    ]);
    expect(inspect(secret)).toBe('[REDACTED:SIGNING_KEY]');
    const unnamed = SecretBytes.of(BYTES);
    expect(unnamed.name).toBeUndefined();
    expect([unnamed.redacted(), String(unnamed), JSON.stringify(unnamed)]).toEqual([
        REDACTED,
        REDACTED,
        `"${REDACTED}"`,
    ]);
});

test('secret bytes are copied in and out', () => {
    const given = Uint8Array.of(1, 2, 3);
    const secret = SecretBytes.of(given);
    given[0] = 9;
    expect(secret.expose()).toEqual(Uint8Array.of(1, 2, 3));
    secret.expose()[1] = 9;
    expect(secret.expose()).toEqual(Uint8Array.of(1, 2, 3));
    expect(secret.expose().buffer).toBeInstanceOf(ArrayBuffer);
});

test('secret bytes made from a Buffer hold a copy of it, and expose a copy that is no view', () => {
    // `slice` of a Node Buffer is a view of its memory, not a copy.
    const given = Buffer.from([1, 2, 3]);
    const secret = SecretBytes.of(given);
    given[0] = 9;
    expect(secret.expose()).toEqual(Uint8Array.of(1, 2, 3));
    const exposed = secret.expose();
    exposed.fill(0);
    expect(secret.expose()).toEqual(Uint8Array.of(1, 2, 3));
    expect(given).toEqual(Buffer.from([9, 2, 3]));
    const pooled = Buffer.from('a pooled buffer shares its memory with others');
    const held = SecretBytes.of(pooled.subarray(2, 8));
    expect(held.expose().buffer.byteLength).toBe(6);
    expect(held.expose().byteOffset).toBe(0);
});

test('secret bytes are the same by their name and every byte', () => {
    const key = SecretBytes.named('KEY', Uint8Array.of(1, 2, 3));
    expect(key.sameAs(new SecretBytes(Uint8Array.of(1, 2, 3), 'KEY'))).toBe(true);
    for (const other of [
        SecretBytes.named('KEY', Uint8Array.of(1, 2, 4)),
        SecretBytes.named('KEY', Uint8Array.of(1, 2)),
        SecretBytes.named('KEY', Uint8Array.of(1, 2, 3, 0)),
        SecretBytes.named('OTHER', Uint8Array.of(1, 2, 3)),
        SecretBytes.of(Uint8Array.of(1, 2, 3)),
    ]) {
        expect(key.sameAs(other)).toBe(false);
        expect(other.sameAs(key)).toBe(false);
    }
    expect(SecretBytes.of(new Uint8Array()).sameAs(SecretBytes.of(new Uint8Array()))).toBe(true);
});

test('secret bytes match what is presented by every byte, whatever their name or expiry', () => {
    const key = SecretBytes.named('KEY', Uint8Array.of(1, 2, 3)).withExpires(new Date(0));
    expect(key.matches(Uint8Array.of(1, 2, 3))).toBe(true);
    for (const presented of [
        Uint8Array.of(1, 2),
        Uint8Array.of(1, 2, 3, 1, 2, 3),
        Uint8Array.of(1, 2, 4),
        new Uint8Array(),
    ]) {
        expect(key.matches(presented)).toBe(false);
    }
});

test('a value that holds secret bytes is shown as the secret, and its bytes leave by its own method', () => {
    const named = Key.of(SecretBytes.named('KEY', BYTES));
    expect(named.name()).toBe('KEY');
    expect(named.exposeBytes()).toEqual(BYTES);
    expect([named.redacted(), String(named), JSON.stringify(named), inspect(named)]).toEqual([
        '[REDACTED:KEY]',
        '[REDACTED:KEY]',
        '"[REDACTED:KEY]"',
        '[REDACTED:KEY]',
    ]);
    const unnamed = Key.of(SecretBytes.of(BYTES));
    expect(unnamed.name()).toBeUndefined();
    expect(String(unnamed)).toBe(REDACTED);
});

test('no showing a program has shows the bytes', () => {
    const secret = SecretBytes.named('KEY', BYTES);
    const key = Key.of(secret);
    const holders: unknown[] = [secret, key, { secret, key }, [secret, key], new Map([[1, key]])];
    for (const holder of holders) {
        const shown = [
            JSON.stringify(holder),
            String(holder),
            inspect(holder),
            inspect(holder, { showHidden: true, depth: Infinity }),
            inspect(holder, { customInspect: false, depth: Infinity }),
            inspect(holder, {
                showHidden: true,
                customInspect: false,
                depth: Infinity,
                getters: true,
            }),
            format('%s %o %O %j', holder, holder, holder, holder),
            JSON.stringify(structuredClone(holder)),
            inspect(structuredClone(holder), { showHidden: true, depth: Infinity }),
            JSON.stringify(holder instanceof Map ? [...holder] : Object.entries(holder as object)),
            JSON.stringify({ ...(holder as object) }),
        ];
        for (const one of shown) {
            expect(one).not.toContain(VALUE);
            expect(one).not.toContain(BYTES.join(','));
        }
        expect(shown.join('')).toContain('REDACTED');
    }
});

test('secret bytes that carry their expiry say when they stop being good, as a secret text does', () => {
    const until = new Date('2026-12-14T13:00:00Z');
    const key = SecretBytes.named('SIGNING_KEY', BYTES);
    const minted = key.withExpires(until);
    expect(minted.expires).toEqual(until);
    expect(minted.expires).not.toBe(minted.expires);
    expect(key.expires).toBeUndefined();
    expect(minted.expose()).toEqual(BYTES);
    expect([minted.redacted(), JSON.stringify(minted), inspect(minted)]).toEqual([
        '[REDACTED:SIGNING_KEY]',
        '"[REDACTED:SIGNING_KEY]"',
        '[REDACTED:SIGNING_KEY]',
    ]);
    expect(minted.expiredAt(new Date(until.getTime() - 1))).toBe(false);
    expect(minted.expiredAt(until)).toBe(true);
    expect(key.expiredAt(new Date(8.64e15))).toBe(false);
    expect(minted.sameAs(key.withExpires(new Date(until)))).toBe(true);
    expect(minted.sameAs(key)).toBe(false);
    expect(key.sameAs(minted)).toBe(false);
    expect(minted.sameAs(key.withExpires(new Date(until.getTime() + 1)))).toBe(false);
    expect(() => key.withExpires(new Date(Number.NaN))).toThrow(RangeError);
    expect(() => minted.expiredAt(new Date(Number.NaN))).toThrow(RangeError);
});
