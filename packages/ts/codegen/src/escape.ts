// Which characters are written as escapes, and how each language spells one.

import { isControl } from '@nightworksio/lunarlight-shared';
import { isInvisible } from '@nightworksio/lunarlight-shown';

/**
 * A language code is generated in: `rust` (edition 2024), `typescript` (and JavaScript as
 * ECMAScript 2025 writes it, in a module), `php` (8.4 and 8.5), `python` (3), `go`, `java` and
 * `swift`. These are the languages generated SDKs, typed accessors and plugins are written in,
 * Python, in which a plugin that writes them may itself be written, and Go, Java and Swift, in which
 * a package has its words and its tables. The types of a schema are written in {@link GENERATED}.
 */
export type Language = 'rust' | 'typescript' | 'php' | 'python' | 'go' | 'java' | 'swift';

/** Every language, in the order of their names. */
export const LANGUAGES: readonly Language[] = [
    'go',
    'java',
    'php',
    'python',
    'rust',
    'swift',
    'typescript',
];

/** Each language a generator writes the types of a schema in, in the order of their names. */
export const GENERATED = ['php', 'python', 'rust', 'typescript'] as const;

/**
 * The spaces of Unicode 16 (general category `Zs`) other than U+0020. Each shows as a space and is
 * not one, so a reader takes a text that holds one for another; written as escapes, they are seen
 * for what they are. Written out, as the Rust crate writes them.
 */
const MOST_SPACES: ReadonlySet<number> = new Set([
    0xa0, 0x1680, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2006, 0x2007, 0x2008, 0x2009,
    0x200a, 0x202f, 0x205f, 0x3000,
]);

/** Thrown for a text that holds half a character, which the Rust crate is never handed. */
export class HalfCharacter extends TypeError {
    constructor() {
        super('the text holds half of a character, a surrogate without its pair');
    }
}

/** The characters of `text`, each with its code point. */
export function* characters(text: string): Generator<[string, number]> {
    for (const character of text) {
        const point = Number(character.codePointAt(0));
        if (point >= 0xd800 && point <= 0xdfff) {
            throw new HalfCharacter();
        }
        yield [character, point];
    }
}

/**
 * Whether the character `character`, whose code point is `point`, is written as an escape wherever
 * it stands: a control character ({@link isControl}), one that shows as nothing or ends a line
 * without being a line feed ({@link isInvisible}), a space that is not U+0020, and, where only ASCII
 * is written, every character past `~`, the last that ASCII prints.
 */
export function hidden(character: string, point: number, ascii: boolean): boolean {
    return (
        isControl(point) ||
        (ascii && point > 0x7e) ||
        MOST_SPACES.has(point) ||
        isInvisible(character)
    );
}

/**
 * The character `character`, whose code point is `point`, as `language` escapes it in a string:
 * `\n`, `\r` and `\t` in every language, and any other by its code point, in lower-case
 * hexadecimal. Rust, PHP and Swift write `\u{…}`; TypeScript and Python write `\x` up to U+00FF,
 * then four digits after `\u`, and above the basic plane TypeScript writes `\u{…}` and Python eight
 * digits after `\U`. Go writes those eight for any character, and Java four after `\u` for each unit
 * of its UTF-16.
 */
export function spell(language: Language, character: string, point: number): string {
    const hex = point.toString(16);
    switch (true) {
        case character === '\n':
            return String.raw`\n`;
        case character === '\r':
            return String.raw`\r`;
        case character === '\t':
            return String.raw`\t`;
        case language === 'rust' || language === 'php' || language === 'swift':
            return String.raw`\u{${hex}}`;
        case language === 'go':
            return String.raw`\U` + hex.padStart(8, '0');
        case language === 'java':
            return units(character);
        case point <= 0xff:
            return String.raw`\x` + hex.padStart(2, '0');
        case point <= 0xffff:
            return String.raw`\u` + hex.padStart(4, '0');
        case language === 'python':
            return String.raw`\U` + hex.padStart(8, '0');
        default:
            return String.raw`\u{${hex}}`;
    }
}

/** The units of UTF-16 `character` is, each as Java escapes one. */
function units(character: string): string {
    let written = '';
    for (let at = 0; at < character.length; at++) {
        written += String.raw`\u` + character.charCodeAt(at).toString(16).padStart(4, '0');
    }
    return written;
}

/**
 * The character `character` in the text of a comment, which reads no escape: a tab as it is, any
 * other character {@link hidden} finds as `language` would escape it in a string, so that it is
 * seen and does nothing, and every other character as itself. Java reads `\u` and what follows it
 * before it reads a comment, so there a backslash is written as two, the second of which begins no
 * escape.
 */
export function shown(language: Language, character: string, point: number): string {
    if (language === 'java' && character === '\\') {
        return '\\\\';
    }
    return character !== '\t' && hidden(character, point, false)
        ? spell(language, character, point)
        : character;
}
