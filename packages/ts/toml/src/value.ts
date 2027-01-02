// A value of a TOML file, read from what the file writes and written so that a TOML reader reads
// back exactly it, as the Rust crate's `toml::Value` is.

import { LEAST_I64, MOST_I64, pairs, upperHex, wellFormed } from '@nightworksio/lunarlight-shared';
import type { Scalar } from './document.ts';

/** The bytes a value written for no file may take: as many as it needs. */
const UNBOUNDED = Number.POSITIVE_INFINITY;

/** The kinds of a {@link TomlValue}, by the names every language gives them. */
export type TomlKind = 'text' | 'integer' | 'bool' | 'list' | 'table' | 'inline';

/**
 * A value a TOML file holds, of a type every language reads the same way: text, an integer that
 * fits in 64 bits, a boolean, a list of them, or a table of them, each key with its value in the
 * order they are written.
 *
 * Where a header can open it, a table set into a file is written as a section of its own, `[a.b]`
 * and its keys' lines, and a list of tables as an array of tables, `[[a.b]]` for each item;
 * anywhere else, in an inline table or an array, in braces. An `inline` table is written in braces
 * wherever it goes, `token = { secret = "NAME" }`, and a list of them is an array, never an array
 * of tables. A table read from a file is always a `table`, however the file writes it.
 *
 * A float has no one spelling in every language, and a date or a time is held differently by each
 * reader, so neither is one: reading one answers nothing, and a caller that sets one writes it as
 * text. A setting may be a credential, so what it holds is kept where no inspection or
 * serialisation shows it.
 */
export class TomlValue {
    /** `text`, `integer`, `bool`, `list`, `table` or `inline`. */
    readonly kind: TomlKind;
    /** What it holds: a list's items, each of which keeps what it holds to itself. */
    readonly #held: string | bigint | boolean | readonly TomlValue[];
    /** A table's keys, each with its value, in their order; none for any other value. */
    readonly #entries: readonly (readonly [string, TomlValue])[];

    private constructor(
        kind: TomlKind,
        held: string | bigint | boolean | readonly TomlValue[],
        entries: readonly (readonly [string, TomlValue])[] = [],
    ) {
        this.kind = kind;
        this.#held = held;
        this.#entries = entries;
    }

    /**
     * Text, of any of TOML's four kinds of string. Half a character, which a string of JavaScript
     * may hold and no UTF-8 can, is U+FFFD, the character a file's UTF-8 holds in its place.
     */
    static text(text: string): TomlValue {
        return new TomlValue('text', wellFormed(text));
    }

    /**
     * An integer, in decimal, hexadecimal, octal or binary, with `_` between its digits or not.
     *
     * @throws {RangeError} for one that 64 bits do not hold, which a TOML reader refuses
     */
    static integer(integer: bigint): TomlValue {
        if (integer < LEAST_I64 || integer > MOST_I64) {
            throw new RangeError('a TOML integer is held in 64 bits');
        }
        return new TomlValue('integer', integer);
    }

    /** `true` or `false`. */
    static bool(flag: boolean): TomlValue {
        return new TomlValue('bool', flag);
    }

    /** An array, each item a value of its own. */
    static list(items: readonly TomlValue[]): TomlValue {
        return new TomlValue('list', [...items]);
    }

    /**
     * A table, each key with its value, in the order they are written. Half a character in a key is
     * U+FFFD, as in text.
     */
    static table(entries: readonly (readonly [string, TomlValue])[]): TomlValue {
        return new TomlValue(
            'table',
            [],
            entries.map(([key, value]) => [wellFormed(key), value] as const),
        );
    }

    /**
     * A table written in braces wherever it is set, `{ key = value }`, on the line of its key or
     * within the value that holds it: a table its author keeps on one line, such as
     * `token = { secret = "NAME" }`, or a list of them, which is an array and never an array of
     * tables.
     *
     * It is how a table is written, and says what a `table` of the same keys says: the two are
     * {@link TomlValue.equals}, a file is never read as one, an inline table the file writes being a
     * `table` like any other, and one set over a table that already holds its keys leaves that table
     * as it is written.
     */
    static inline(entries: readonly (readonly [string, TomlValue])[]): TomlValue {
        return new TomlValue(
            'inline',
            [],
            entries.map(([key, value]) => [wellFormed(key), value] as const),
        );
    }

    /** The text of a `text` value; `undefined` for any other. */
    said(): string | undefined {
        return typeof this.#held === 'string' ? this.#held : undefined;
    }

    /** The integer of an `integer` value; `undefined` for any other. */
    number(): bigint | undefined {
        return typeof this.#held === 'bigint' ? this.#held : undefined;
    }

    /** The boolean of a `bool` value; `undefined` for any other. */
    flag(): boolean | undefined {
        return typeof this.#held === 'boolean' ? this.#held : undefined;
    }

    /** The items of a list; none for any other value. */
    items(): TomlValue[] {
        return typeof this.#held === 'object' ? [...this.#held] : [];
    }

    /** The keys of a table or an inline one, each with its value, in their order; none for any other value. */
    entries(): [string, TomlValue][] {
        return pairs(this.#entries);
    }

    /**
     * Whether `other` is the same value: of the same kind, holding the same, a table's keys in the
     * same order, written in braces or not.
     */
    equals(other: TomlValue): boolean {
        const [mine, theirs] = [this.items(), other.items()];
        const [keys, others] = [this.#entries, other.#entries];
        return (
            this.#form() === other.#form() &&
            (typeof this.#held === 'object' || this.#held === other.#held) &&
            mine.length === theirs.length &&
            mine.every((item, index) => theirs[index]?.equals(item) === true) &&
            keys.length === others.length &&
            keys.every(([key, value], index) => {
                const theirs = others[index];
                return theirs?.[0] === key && theirs[1].equals(value);
            })
        );
    }

    /** The kind a value is told by in {@link TomlValue.equals}: a table's for an inline one. */
    #form(): TomlKind {
        return this.kind === 'inline' ? 'table' : this.kind;
    }

    /**
     * @internal Whether the value is written as sections of its own where a header can open it: a
     * table, or a list that holds tables and nothing else, which is an array of tables. An empty
     * list is an array, and so is a list that holds an `inline` table.
     */
    sectioned(): boolean {
        // Only a list holds items.
        const items = this.items();
        return (
            this.kind === 'table' ||
            (items.length > 0 && items.every((item) => item.kind === 'table'))
        );
    }

    /**
     * @internal The value at the key path `keys` written as sections, each line ended by `end`: a
     * table its header and the lines of its keys, an array of tables a `[[…]]` header and its item's
     * lines for each item. A table's own tables and arrays of tables follow its lines, each after a
     * blank line, as TOML has every line of a section before the next header. A value that is not
     * {@link TomlValue.sectioned} writes nothing.
     *
     * It is written only until it is longer than `most`. Each header names its table's whole key
     * path, which the file may write as long as it likes, so what a value of many tables is written
     * as grows with that path for each of them: what passes the bytes a file may have is refused for
     * them, so it is written no further. A string is no longer than its UTF-8, so one past `most` is
     * past as many bytes.
     */
    sections(keys: readonly string[], end: string, most: number = UNBOUNDED): string {
        if (this.kind === 'table') {
            const header = `[${dottedKey(keys)}]${end}`;
            return header + body(this.#entries, keys, end, most - header.length);
        }
        if (!this.sectioned()) {
            return '';
        }
        let out = '';
        for (const [index, item] of this.items().entries()) {
            if (out.length > most) {
                break;
            }
            out += `${index > 0 ? end : ''}[[${dottedKey(keys)}]]${end}`;
            out += body(item.#entries, keys, end, most - out.length);
        }
        return out;
    }

    /**
     * @internal What a table says, written below its header, which names it by the key path `keys`:
     * the lines of its keys, a text on a line of its own as `texts` spells one, and its sections, as
     * {@link TomlValue.sections} writes them and as far.
     */
    lines(keys: readonly string[], end: string, most: number, texts: Scalar): string {
        return body(this.#entries, keys, end, most, texts);
    }

    /**
     * @internal Whether its lists and tables are nested more than `most` deep, a list or a table in
     * no other one deep: found on a stack of its own, and never looked for past `most`, so that no
     * value is too deep to be asked about.
     */
    nestedPast(most: number): boolean {
        const open: [TomlValue, number][] = [[this, 0]];
        for (let next = open.pop(); next !== undefined; next = open.pop()) {
            const [value, outer] = next;
            if (value.kind === 'list' || value.kind === 'table' || value.kind === 'inline') {
                const depth = outer + 1;
                if (depth > most) {
                    return true;
                }
                for (const item of value.items()) {
                    open.push([item, depth]);
                }
                for (const [, item] of value.#entries) {
                    open.push([item, depth]);
                }
            }
        }
        return false;
    }

    /**
     * @internal The key path within the value of the first key a table of it holds twice, which no
     * TOML reader takes; an item of a list is the step of its index. Nothing where every table
     * holds each key once.
     */
    repeated(): string[] | undefined {
        const seen = new Set<string>();
        const twice = this.#entries.find(([key]) => seen.size === seen.add(key).size);
        if (twice !== undefined) {
            return [twice[0]];
        }
        const within: [string, TomlValue][] =
            this.kind === 'list'
                ? this.items().map((item, index) => [String(index), item])
                : this.entries();
        for (const [step, item] of within) {
            const steps = item.repeated();
            if (steps !== undefined) {
                return [step, ...steps];
            }
        }
        return undefined;
    }

    /**
     * @internal The value as TOML writes it: text in the quotes `spelt` names where it can be, and
     * in double quotes on one line otherwise, an integer in decimal, an array's items parted by
     * `, `, and a table in braces, `{ key = value }`, or `{}` where it is empty.
     *
     * A text written over one keeps its quotes where it can, as the author chose them, which is why
     * `spelt` is asked. Text in single quotes stays in them where nothing in it needs an escape.
     * Text in three quotes stays in them where it has a line feed, each line on a line of its own
     * after one that opens it, so that a change to one line of it changes one line of the file;
     * text of one line is written on one, in double quotes. An item of a list is always in double
     * quotes on one line: a list is written whole, with no item of it the author's.
     */
    written(spelt: Scalar): string {
        const held = this.#held;
        if (typeof held === 'string') {
            return textWritten(held, spelt);
        }
        if (this.kind === 'table' || this.kind === 'inline') {
            const entries = this.#entries.map(
                ([step, item]) => `${key(step)} = ${item.written('basic')}`,
            );
            return entries.length === 0 ? '{}' : `{ ${entries.join(', ')} }`;
        }
        if (typeof held === 'object') {
            return `[${held.map((item) => item.written('basic')).join(', ')}]`;
        }
        return String(held);
    }
}

/**
 * The lines of the keys of a table's `entries` at the key path `keys`, each text as `texts` spells
 * one, and after them the sections of its own tables and arrays of tables, written only until it is
 * longer than `most`.
 */
function body(
    entries: readonly (readonly [string, TomlValue])[],
    keys: readonly string[],
    end: string,
    most: number,
    texts: Scalar = 'basic',
): string {
    let out = entries
        .filter(([, item]) => !item.sectioned())
        .map(([step, item]) => `${key(step)} = ${item.written(texts)}${end}`)
        .join('');
    for (const [step, item] of entries.filter(([, held]) => held.sectioned())) {
        if (out.length > most) {
            break;
        }
        out += end;
        out += item.sections([...keys, step], end, most - out.length);
    }
    return out;
}

/** Whether `character` is a control character no TOML string or comment holds as it is. */
export function control(character: string): boolean {
    return /[\0-\b\n-\u001F\u007F]/u.test(character);
}

/** The short escapes TOML 1.0 has for the characters a basic string escapes. */
const SHORT: Readonly<Record<string, string>> = {
    '"': String.raw`\"`,
    '\\': String.raw`\\`,
    '\b': String.raw`\b`,
    '\t': String.raw`\t`,
    '\n': String.raw`\n`,
    '\f': String.raw`\f`,
    '\r': String.raw`\r`,
};

/**
 * `text` in double quotes, a `"`, a `\` and every control character escaped: by its short escape
 * where TOML 1.0 has one, and by its code otherwise, which every TOML reader reads. Half a
 * character, which a string of JavaScript may hold and no UTF-8 can, is written as U+FFFD, the
 * character the file's UTF-8 holds in its place.
 */
export function quoted(text: string): string {
    return `"${wellFormed(text).replace(/["\\\0-\u001F\u007F]/gu, escaped)}"`;
}

/** `character` as a basic string holds it: by its escape where it needs one, as {@link quoted} says. */
function escaped(character: string): string {
    if (!/["\\\0-\u001F\u007F]/u.test(character)) {
        return character;
    }
    return SHORT[character] ?? String.raw`\u00${upperHex(Number(character.codePointAt(0)), 2)}`;
}

/** `text` in the quotes `spelt` names where it can be in them, as {@link TomlValue.written} says. */
function textWritten(text: string, spelt: Scalar): string {
    const lines = text.includes('\n');
    if (spelt === 'literal' && !/['\0-\b\n-\u001F\u007F]/u.test(text)) {
        return `'${text}'`;
    }
    if (spelt === 'multi_literal' && lines && literalLinesHold(text)) {
        return `'''\n${text}'''`;
    }
    if ((spelt === 'multi_basic' || spelt === 'multi_literal') && lines) {
        return linesWritten(text);
    }
    return quoted(text);
}

/**
 * Whether `text` can be written between three single quotes, which escape nothing: it holds no
 * control character but a line feed and a tab, no three single quotes in a row, and does not end
 * in one, which would be read as one of the three that close it.
 */
function literalLinesHold(text: string): boolean {
    return (
        !text.includes("'''") && !text.endsWith("'") && !/[\0-\b\u000B-\u001F\u007F]/u.test(text)
    );
}

/**
 * `text` between three double quotes, a line feed after those that open it, which TOML does not
 * read as text, and each of its line feeds as it is. A double quote is written as it is but where
 * it would be the third in a row, or the last of the text, where it would close the string.
 */
function linesWritten(text: string): string {
    const characters = Array.from(text);
    let out = '"""\n';
    let run = 0;
    for (const [at, character] of characters.entries()) {
        if (character === '"') {
            run += 1;
            if (run === 3 || at === characters.length - 1) {
                out += String.raw`\"`;
                run = 0;
            } else {
                out += '"';
            }
        } else {
            run = 0;
            out += character === '\n' ? '\n' : escaped(character);
        }
    }
    return `${out}"""`;
}

/** Whether `character` may be in a bare key: an ASCII letter or digit, `_` or `-`. */
export function bareKey(character: string): boolean {
    return /[\w-]/u.test(character);
}

/** The key `step` as TOML writes it: bare where every character of it may be, and quoted otherwise. */
export function key(step: string): string {
    return /^[\w-]+$/u.test(step) ? step : quoted(step);
}

/** The keys `steps` as one dotted key. */
export function dottedKey(steps: readonly string[]): string {
    return steps.map(key).join('.');
}

/** The prefix of each base an integer may be written in but decimal, and its digits. */
const BASES: Readonly<Record<string, RegExp>> = {
    '0x': /^[\dA-Fa-f]+$/u,
    '0o': /^[0-7]+$/u,
    '0b': /^[01]+$/u,
};

/**
 * The integer a bare value `word` writes, as TOML reads one: a sign and decimal digits without a
 * leading zero, or `0x`, `0o` or `0b` and digits of that base without a sign; a `_` only between
 * two digits. Nothing for any other word, and for one past 64 bits.
 */
export function integer(word: string): bigint | undefined {
    const prefix = word.slice(0, 2);
    const base = BASES[prefix];
    const digits = base === undefined ? word.replace(/^[+-]/u, '') : word.slice(2);
    if (base === undefined && /^0./u.test(digits)) {
        return undefined;
    }
    const parts = digits.split('_');
    if (!parts.every((part) => (base ?? /^\d+$/u).test(part))) {
        return undefined;
    }
    const magnitude = BigInt((base === undefined ? '' : prefix) + parts.join(''));
    const value = word.startsWith('-') ? -magnitude : magnitude;
    return value < LEAST_I64 || value > MOST_I64 ? undefined : value;
}
