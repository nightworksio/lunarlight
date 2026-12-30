// A colour, as a style sheet and a design file write one.

/** The digits of hex, of either case. */
const HEX = '0123456789abcdefABCDEF';

/**
 * Whether `text` is a colour in hex: `#` and three, four, six or eight hex digits of either case,
 * `#fff`, `#fffa`, `#ffffff` and `#ffffff80`, the forms CSS reads, with alpha or without.
 */
export function isColor(text: string): boolean {
    const digits = text.slice(1);
    return (
        text.startsWith('#') &&
        [3, 4, 6, 8].includes(digits.length) &&
        Array.from(digits).every((digit) => HEX.includes(digit))
    );
}
