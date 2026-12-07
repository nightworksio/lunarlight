import { expect, test } from 'vitest';

import { draw } from '../src/draw.ts';

test('a draw is two bytes big-endian, or none where the host has none', () => {
    expect(
        draw((bytes) => {
            bytes.set([0x12, 0x34]);
        }),
    ).toBe(0x1234);
    expect(
        draw(() => {
            throw new Error('no bytes');
        }),
    ).toBeUndefined();
    const drawn = draw();
    expect(drawn).toBeGreaterThanOrEqual(0);
    expect(drawn).toBeLessThanOrEqual(0xffff);
});
