import { expect, test } from 'vitest';

import { decimal, digits, leadingDigits } from '../src/index.ts';

/** `text` as its bytes of UTF-8. */
const utf8 = (text: string): Uint8Array => new TextEncoder().encode(text);

test('digits are ASCII digits, one at least, in a text or its bytes', () => {
    for (const text of ['0', '9', '0123456789', '000']) {
        expect(digits(text), text).toBe(true);
        expect(digits(utf8(text)), text).toBe(true);
    }
    for (const text of ['', ' 1', '1 ', '-1', '+1', '1.0', '1e3', '/', ':', '٣', '１']) {
        expect(digits(text), text).toBe(false);
        expect(digits(utf8(text)), text).toBe(false);
    }
});

test('leading digits end where a digit does not follow', () => {
    expect(leadingDigits('')).toBe(0);
    expect(leadingDigits('a1')).toBe(0);
    expect(leadingDigits('12a3')).toBe(2);
    expect(leadingDigits('123')).toBe(3);
    expect(leadingDigits(utf8('1٣'))).toBe(1);
});

test('a decimal is read within its bound', () => {
    expect(decimal('0', 0n)).toBe(0n);
    expect(decimal('1', 0n)).toBeUndefined();
    expect(decimal('0099', 99n)).toBe(99n);
    expect(decimal('100', 99n)).toBeUndefined();
    expect(decimal('18446744073709551615', 2n ** 64n - 1n)).toBe(2n ** 64n - 1n);
    expect(decimal('18446744073709551616', 2n ** 64n - 1n)).toBeUndefined();
    expect(decimal(utf8('255'), 255n)).toBe(255n);
    for (const text of ['', '1a', 'a1', ' 1', '-0', '1_000', '٣']) {
        expect(decimal(text, 2n ** 64n - 1n), text).toBeUndefined();
    }
});
