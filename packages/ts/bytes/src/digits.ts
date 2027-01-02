// Decimal digits read as a number, as the Rust crate's `digits`, `leading_digits` and `decimal`
// read them: ASCII digits alone, and a value within the bound the caller names, refused past it.

/** Whether the character or the byte `code` is an ASCII digit. */
function isDigit(code: number): boolean {
    return code >= 0x30 && code <= 0x39;
}

/** The characters of `text`, or its bytes, each as its number: a digit is ASCII in either. */
function codes(text: string | Uint8Array): number[] {
    return typeof text === 'string'
        ? Array.from(text, (character) => Number(character.codePointAt(0)))
        : Array.from(text);
}

/** Whether `text`, a text or its bytes, is ASCII digits, one at least. */
export function digits(text: string | Uint8Array): boolean {
    const all = codes(text);
    return all.length > 0 && all.every((code) => isDigit(code));
}

/** How many ASCII digits `text`, a text or its bytes, starts with. */
export function leadingDigits(text: string | Uint8Array): number {
    const all = codes(text);
    const after = all.findIndex((code) => !isDigit(code));
    return after < 0 ? all.length : after;
}

/**
 * The number the ASCII digits `text` write, zeros before them taken as nothing, in a `bigint`;
 * nothing where `text` is not {@link digits} or the number is past `most`.
 */
export function decimal(text: string | Uint8Array, most: bigint): bigint | undefined {
    if (!digits(text)) {
        return undefined;
    }
    let value = 0n;
    for (const code of codes(text)) {
        value = value * 10n + BigInt(code - 0x30);
        if (value > most) {
            return undefined;
        }
    }
    return value;
}
