// How a new scalar and a new key are written, so that each reads back as itself, as the Rust
// crate's edit writes them.
//
// A value is written in the style the value it replaces was written in where that style can hold
// it. Text is written plainly only where the core schema reads it back as the same text and no
// reader could take it for anything else; in single quotes where it holds no line break and
// nothing that does not print; and in double quotes, which hold anything, otherwise. The rules are
// a little stricter than YAML's own, so that a reader of YAML 1.1, which breaks lines at more
// characters, reads the same text.

import { plain } from './scalar.ts';
import type { ScalarStyle } from './tokens.ts';

/** A value written at a path: `null`, a boolean, an integer as a `bigint`, or text. */
export type Scalar = null | boolean | bigint | string;

/**
 * The characters that stand in a line as themselves in every reader: what YAML prints, but for
 * `U+0085`, `U+2028` and `U+2029`, which end a line in YAML 1.1, and the byte order mark.
 */
const STANDS =
    /^[\t -~\u00a0-\u2027\u202a-\ud7ff\ue000-\ufefe\uff00-\ufffd\u{10000}-\u{10FFFF}]*$/u;

/** Whether every character of `text` stands as itself in a line. */
export function stands(text: string): boolean {
    return STANDS.test(text);
}

/** The characters that cannot start a plain scalar, as YAML's indicators, and a space. */
const INDICATORS = '-?:,[]{}#&*!|>\'"%@` ';

/** The escapes YAML writes for the characters it names. */
const ESCAPES: Readonly<Record<string, string>> = {
    '"': String.raw`\"`,
    '\\': '\\\\',
    '\0': String.raw`\0`,
    '\u0007': String.raw`\a`,
    '\b': String.raw`\b`,
    '\t': String.raw`\t`,
    '\n': String.raw`\n`,
    '\v': String.raw`\v`,
    '\f': String.raw`\f`,
    '\r': String.raw`\r`,
    '\u001B': String.raw`\e`,
};

/**
 * `value` as it is written where a scalar written in `old` stood, or under a new key where there
 * was none. `flow` says the scalar stands inside a flow collection, where `,`, `[`, `]`, `{` and
 * `}` end a plain one.
 */
export function scalar(value: Scalar, old: ScalarStyle | undefined, flow: boolean): string {
    if (typeof value !== 'string') {
        // `null`, `true`, `false` or the integer's digits, as the core schema reads them back.
        return String(value);
    }
    if (old === 'double') {
        return double(value);
    }
    if (old === 'single' && STANDS.test(value)) {
        return single(value);
    }
    if (plainFits(value, flow)) {
        return value;
    }
    return STANDS.test(value) ? single(value) : double(value);
}

/** `name` as a key of a block mapping is written: plainly where it reads back as itself. */
export function key(name: string): string {
    if (name !== '<<' && plainFits(name, false)) {
        return name;
    }
    return STANDS.test(name) ? single(name) : double(name);
}

/**
 * Whether `text` can be written plainly: the core schema reads it as text; it starts with no
 * indicator and no space, ends with no space and no `:`, holds no tab, no `: `, no ` #` and nothing
 * that does not stand as itself, and is no document marker. Inside a flow collection it holds none
 * of `,[]{}:` either.
 */
function plainFits(text: string, flow: boolean): boolean {
    return (
        plain(text) === undefined &&
        !INDICATORS.includes(text.charAt(0)) &&
        !text.endsWith(' ') &&
        !text.endsWith(':') &&
        !text.includes('\t') &&
        !text.includes(': ') &&
        !text.includes(' #') &&
        !text.startsWith('...') &&
        STANDS.test(text) &&
        !(flow && /[,[\]{}:]/u.test(text))
    );
}

/** `text` between single quotes, each quote in it written twice. */
function single(text: string): string {
    return `'${text.replaceAll("'", "''")}'`;
}

/**
 * `text` between double quotes, with `"` and `\` escaped, and every character that does not stand
 * as itself, the tab among them, written as YAML's escape for it.
 */
function double(text: string): string {
    let written = '"';
    for (const character of text) {
        written += ESCAPES[character] ?? (STANDS.test(character) ? character : escaped(character));
    }
    return `${written}"`;
}

/**
 * YAML's escape of `character` by its number: `\x` and two digits up to U+009F, `\u` and four
 * past it, where every character that does not stand is from U+2028 on.
 */
function escaped(character: string): string {
    const code = Number(character.codePointAt(0));
    return code <= 0x9f
        ? String.raw`\x` + code.toString(16).padStart(2, '0')
        : String.raw`\u` + code.toString(16);
}
