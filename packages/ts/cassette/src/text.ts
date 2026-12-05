// Text as the Rust crate reads it, which every implementation of the format reads alike: its
// spaces are Unicode's White_Space, and its comparisons of names ignore the case of ASCII alone.

/** The characters of Unicode's White_Space, as ranges of code points. */
const SPACES: readonly (readonly [number, number])[] = [
    [0x09, 0x0d],
    [0x20, 0x20],
    [0x85, 0x85],
    [0xa0, 0xa0],
    [0x1680, 0x1680],
    [0x2000, 0x200a],
    [0x2028, 0x2029],
    [0x202f, 0x202f],
    [0x205f, 0x205f],
    [0x3000, 0x3000],
];

/** Whether `character` is a space as Unicode says. */
export function isSpace(character: string): boolean {
    const point = Number(character.codePointAt(0));
    return SPACES.some(([first, last]) => point >= first && point <= last);
}

/** `text` without the spaces before it. */
export function trimStart(text: string): string {
    const characters = Array.from(text);
    const first = characters.findIndex((character) => !isSpace(character));
    return first < 0 ? '' : characters.slice(first).join('');
}

/** `text` without the spaces after it. */
export function trimEnd(text: string): string {
    const characters = Array.from(text);
    const last = characters.findLastIndex((character) => !isSpace(character));
    return characters.slice(0, last + 1).join('');
}

/** `text` without the spaces around it. */
export function trim(text: string): string {
    return trimEnd(trimStart(text));
}

/** `text` with each ASCII capital as its small letter, and every other character as it is. */
export function lower(text: string): string {
    return text.replace(/[A-Z]/gu, (capital) => String.fromCharCode(capital.charCodeAt(0) + 32));
}

/** Whether `one` and `other` are the same text, whatever the case of their ASCII letters. */
export function sameName(one: string, other: string): boolean {
    return lower(one) === lower(other);
}

/** The length of `text` in bytes of UTF-8. */
export function bytesIn(text: string): number {
    let length = 0;
    for (const character of text) {
        const point = Number(character.codePointAt(0));
        length += point < 0x80 ? 1 : point < 0x800 ? 2 : point < 0x10000 ? 3 : 4;
    }
    return length;
}
