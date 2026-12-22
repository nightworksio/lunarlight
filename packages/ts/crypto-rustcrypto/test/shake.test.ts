import { hex } from '@nightworksio/lunarlight-encoding';
import { expect, test } from 'vitest';

import { Shake, shake256 } from '../src/shake.ts';

test("SHAKE128 and SHAKE256 of nothing are FIPS 202's", () => {
    expect(hex(new Shake(128).squeeze(32))).toBe(
        '7f9c2ba4e88f827d616045507605853ed73b8093f6efbc88eb1a6eacfa66ef26',
    );
    expect(hex(shake256(64))).toBe(
        '46b9dd2b0ba88d13233b3feb743eeb243fcd52ea62b81b82b50c27646ed5762f' +
            'd75dc4ddd8c0f200cb05019d67b592f6fc821c49479ab48640292eacb3b7c4be',
    );
});

test('a message longer than a block, and output longer than several, are those of every SHAKE', () => {
    const message = Uint8Array.from({ length: 200 }, (_, at) => at);
    const output = hex(new Shake(128).absorb(message).squeeze(400));
    expect(output.slice(0, 40)).toBe('0c4234ca1e31801ae606f8b8d8e0665c66f42a21');
    expect(output.slice(-40)).toBe('4491ec873fa6be71b2cf3888ff169e5a98c7fa85');
    expect(hex(shake256(300, Uint8Array.of(0x61, 0x62, 0x63))).slice(-40)).toBe(
        '66caa7d8ddcbec7da52b42215c11d5f8ee57f341',
    );
});

test('a message of a whole block, and one a byte short of it, where the padding is one byte', () => {
    expect(hex(shake256(32, new Uint8Array(136)))).toBe(
        'ea947b835fec1f9b0a7eabba901deb7881fd9999a1cbd5ccbb5a9afab7f6fe70',
    );
    expect(hex(shake256(32, new Uint8Array(135)))).toBe(
        '4a6c0970c326babfaeef17f91988d1b4c5e95ed584c21b55b9f92e0d3671ddf9',
    );
});

test('output squeezed a little at a time, and parts absorbed one after another, are the same bytes', () => {
    const message = Uint8Array.from({ length: 200 }, (_, at) => at);
    const whole = new Shake(128).absorb(message).squeeze(400);
    const shake = new Shake(128).absorb(message.subarray(0, 7)).absorb(message.subarray(7));
    const pieces = [shake.squeeze(1), shake.squeeze(167), shake.squeeze(1), shake.squeeze(231)];
    expect(Uint8Array.from(pieces.flatMap((piece) => [...piece]))).toEqual(whole);
    expect(shake256(16, message.subarray(0, 100), message.subarray(100))).toEqual(
        shake256(16, message),
    );
});
