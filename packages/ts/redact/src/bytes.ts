// Text as bytes, which is how every implementation reads it: a length, a class and half a
// character then mean the same in each of them.

import { utf8 } from '@nightworksio/lunarlight-shared';

/** Whether `text` is nothing but white space, which is in every text. */
export function isBlank(text: string): boolean {
    return !/\P{White_Space}/u.test(text);
}

/** Whether a byte is one of some. What is past an end of a text is none of any. */
export type Like = (byte: number | undefined) => boolean;

export function anyOf(characters: string): Like {
    const bytes = utf8(characters);
    return members((byte) => bytes.includes(byte));
}

export function noneOf(characters: string): Like {
    const bytes = utf8(characters);
    return members((byte) => !bytes.includes(byte));
}

/** The bytes that are `like` that, looked up and not asked again. */
export function members(like: (byte: number) => boolean): Like {
    const table = Uint8Array.from({ length: 256 }, (_, byte) => Number(like(byte)));
    return (byte) => table[byte ?? 256] === 1;
}

/** Whether `characters`, which are ASCII, are in `text` at `at`. */
export function has(text: Uint8Array, characters: string, at: number): boolean {
    for (let index = 0; index < characters.length; index++) {
        if (text[at + index] !== characters.codePointAt(index)) {
            return false;
        }
    }
    return true;
}
