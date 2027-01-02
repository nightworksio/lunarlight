// `isLowerHex`, beside the vectors of `vectors/bytes/lower-hex/`: the characters around the sixteen
// digits, and a digit of another script.
import { expect, test } from 'vitest';

import { isLowerHex } from '../src/index.ts';

test('lower hexadecimal is its sixteen digits alone', () => {
    expect(isLowerHex('0123456789abcdef')).toBe(true);
    expect(isLowerHex('')).toBe(true);
    for (const text of ['A', 'g', '-', '0x1', ' 1', '1 ', '1\n', 'é', '٣']) {
        expect(isLowerHex(text), text).toBe(false);
    }
});
