// How a new scalar and a new key are written, so that each reads back as itself, as the Rust
// crate's edit writes them.
//
// A value is written in the style the value it replaces was written in where that style can hold
// it. Text is written plainly only where the core schema reads it back as the same text and no
// reader could take it for anything else; in single quotes where it holds no line break and
// nothing that does not print; and in double quotes, which hold anything, otherwise.
//
// The rules are a little stricter than YAML's own, so that a reader of YAML 1.1, which breaks lines
// at more characters, reads the same lines. What it reads as a type of its own, such as `no`, is
// quoted for it where the caller asks, with the quoting `yaml_1_1`.

import type { Quoting } from './read.ts';
import { plain } from './scalar.ts';
import type { ScalarStyle } from './tokens.ts';
import { typed } from './yaml11.ts';

/**
 * Text with a tag, as `!secret db_password` is: the tag as it is written, with its `!`, and the text
 * it is before. An edit writes one only where its options take tags, as the text it writes is read
 * again. What it says may be a credential, so neither an inspector nor `JSON.stringify` shows it.
 */
export class Tagged {
    readonly #tag: string;
    readonly #text: string;

    constructor(tag: string, text: string) {
        this.#tag = tag;
        this.#text = text;
    }

    /** The tag, as it is written. */
    get tag(): string {
        return this.#tag;
    }

    /** What the scalar says. */
    get text(): string {
        return this.#text;
    }
}

/** A scalar written at a path: `null`, a boolean, an integer as a `bigint`, text, or a {@link Tagged}. */
export type Scalar = null | boolean | bigint | string | Tagged;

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
 * `}` end a plain one, and `quoting` which readers a text is quoted for.
 */
export function scalar(
    value: Scalar,
    old: ScalarStyle | undefined,
    flow: boolean,
    quoting: Quoting,
): string {
    if (value instanceof Tagged) {
        return `${value.tag} ${scalar(value.text, old, flow, quoting)}`;
    }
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
    if (plainFits(value, flow, quoting)) {
        return value;
    }
    return STANDS.test(value) ? single(value) : double(value);
}

/** A name of a tag: the characters of a URI but for `!`, `,`, `[` and `]`, or a `%` and two digits. */
const NAME = String.raw`(?:[-\w#;/?:@&=+$.~*'()]|%[\dA-Fa-f]{2})`;

/**
 * A tag as YAML writes one: `!name`, `!!name` or `!handle!name`, `!` alone, or a verbatim `!<name>`,
 * which alone may hold `!`, `,`, `[` and `]`, as they end any other, or part it.
 */
const TAG = new RegExp(
    String.raw`^!(?:${NAME}*|[-\dA-Za-z]*!${NAME}+|<(?:${NAME}|[!,[\]])+>)$`,
    'u',
);

/** Whether `tag` is a tag as YAML writes one. */
export function isTag(tag: string): boolean {
    return TAG.test(tag);
}

/**
 * `name` as a mapping's key is written, one in braces where `flow` says so: plainly where it reads
 * back as itself, to the readers `quoting` names.
 */
export function key(name: string, flow: boolean, quoting: Quoting): string {
    if (name !== '<<' && plainFits(name, flow, quoting)) {
        return name;
    }
    return STANDS.test(name) ? single(name) : double(name);
}

/**
 * Whether the plain scalar `text` is text to the readers `quoting` names, and no null, boolean,
 * number or any other type of theirs.
 */
export function isText(text: string, quoting: Quoting): boolean {
    return plain(text) === undefined && (quoting === 'core' || !typed(text));
}

/**
 * Whether `text` can be written plainly: the readers `quoting` names read it as text; it starts with no
 * indicator and no space, ends with no space and no `:`, holds no tab, no `: `, no ` #` and nothing
 * that does not stand as itself, and is no document marker. Inside a flow collection it holds none
 * of `,[]{}:` either.
 */
function plainFits(text: string, flow: boolean, quoting: Quoting): boolean {
    return (
        isText(text, quoting) &&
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
