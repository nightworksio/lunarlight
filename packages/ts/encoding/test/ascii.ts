// The bytes of a text of ASCII, which the tests here write a case in.

/** The bytes of an ASCII text, each character as its code. */
export function ascii(text: string): Uint8Array {
    return Uint8Array.from(text, (character) => Number(character.codePointAt(0)));
}
