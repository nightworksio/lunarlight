// The Ed25519 points a strict verifier refuses, as the Rust crate's tests of `ed25519_weak` read
// them.
import { fromHex } from '@nightworksio/lunarlight-encoding';
import { expect, test } from 'vitest';

import { ed25519Weak } from '../src/index.ts';

/** The bytes `hex` writes. */
const point = (hex: string): Uint8Array => fromHex(hex) ?? new Uint8Array();

/** `bytes` with the sign of its `x` set. */
const signed = (bytes: Uint8Array): Uint8Array =>
    Uint8Array.from(bytes, (byte, at) => (at === bytes.length - 1 ? byte | 0x80 : byte));

test('every point of small order is weak with either sign', () => {
    for (const hex of [
        // The neutral point, of order one.
        '0100000000000000000000000000000000000000000000000000000000000000',
        // Of order two.
        'ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f',
        // Of order four.
        '0000000000000000000000000000000000000000000000000000000000000000',
        // Of order eight.
        '26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05',
        'c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a',
    ]) {
        expect(ed25519Weak(point(hex)), hex).toBe(true);
        expect(ed25519Weak(signed(point(hex))), `${hex} signed`).toBe(true);
    }
});

test('a coordinate that is not reduced is weak', () => {
    for (const hex of [
        // The prime, a second spelling of 0.
        'edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f',
        // The prime and one, a second spelling of 1.
        'eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f',
        // The largest the bytes write.
        'ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f',
    ]) {
        expect(ed25519Weak(point(hex)), hex).toBe(true);
        expect(ed25519Weak(signed(point(hex))), `${hex} signed`).toBe(true);
    }
});

test('a point of large order written canonically is not weak', () => {
    for (const hex of [
        // RFC 8032's first public key (section 7.1).
        'd75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a',
        // The base point.
        '5866666666666666666666666666666666666666666666666666666666666666',
        // Next to the points above: y is 2, and the prime less two.
        '0200000000000000000000000000000000000000000000000000000000000000',
        'ebffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f',
        // The bytes of y = 0 with a byte in the middle set.
        '0000000000000000000000000000000100000000000000000000000000000000',
        // Those of the prime less one with a byte in the middle cleared.
        'ecffffffffffffffffffffffffffff00ffffffffffffffffffffffffffffff7f',
    ]) {
        expect(ed25519Weak(point(hex)), hex).toBe(false);
    }
});

test('bytes of another length are no point and left to the verifier', () => {
    expect(ed25519Weak(new Uint8Array())).toBe(false);
    expect(ed25519Weak(new Uint8Array(31))).toBe(false);
    expect(ed25519Weak(new Uint8Array(33))).toBe(false);
});
