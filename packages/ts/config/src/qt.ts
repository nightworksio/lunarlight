// Keys and values as `QSettings` writes and reads them in an INI file, as the Rust crate's `ini::qt`
// does after Qt 6's `qsettings.cpp`: `iniUnescapedKey`, `iniEscapedKey`, `iniUnescapedStringList`
// with `stringToVariant`, and `variantToString` with `iniEscapedString` and `iniEscapedStringList`.
// A JavaScript string is UTF-16, as the text Qt works on is, so a value is read a unit at a time.

import { trimmedEnd, trimmedWhite } from '@nightworksio/lunarlight-bytes';

/** What an {@link IniValue} is. */
export type IniKind = 'text' | 'list' | 'bytes' | 'rect' | 'size' | 'point' | 'invalid' | 'kept';

type Held = string | Uint8Array | readonly number[] | undefined;

/**
 * A value of an INI file, as `QSettings` reads it, as the Rust crate's `ini::Value` holds it: text,
 * a list, bytes, a geometry, no value, or Qt's binary stream kept as written. What it holds is kept
 * where no inspection or serialisation shows it: a setting may be a credential.
 */
export class IniValue {
    /** `text`, `list`, `bytes`, `rect`, `size`, `point`, `invalid` or `kept`. */
    readonly kind: IniKind;
    readonly #held: Held;
    /** A list's items, each of which keeps what it holds to itself. */
    readonly #items: readonly IniValue[];

    private constructor(kind: IniKind, held?: Held, items: readonly IniValue[] = []) {
        this.kind = kind;
        this.#held = held;
        this.#items = items;
    }

    /** Text. */
    static text(text: string): IniValue {
        return new IniValue('text', text);
    }

    /** A list, each item a value of its own. Qt writes a list of one item as that item alone. */
    static list(items: readonly IniValue[]): IniValue {
        return new IniValue('list', undefined, [...items]);
    }

    /** `@ByteArray(…)`: the bytes. */
    static bytes(bytes: Uint8Array): IniValue {
        return new IniValue('bytes', Uint8Array.from(bytes));
    }

    /**
     * `@Rect(x y width height)`.
     *
     * @throws {RangeError} for a number that is not a whole number 32 bits hold, as Qt's are
     */
    static rect(x: number, y: number, width: number, height: number): IniValue {
        return new IniValue('rect', held([x, y, width, height]));
    }

    /**
     * `@Size(width height)`.
     *
     * @throws {RangeError} for a number that is not a whole number 32 bits hold, as Qt's are
     */
    static size(width: number, height: number): IniValue {
        return new IniValue('size', held([width, height]));
    }

    /**
     * `@Point(x y)`.
     *
     * @throws {RangeError} for a number that is not a whole number 32 bits hold, as Qt's are
     */
    static point(x: number, y: number): IniValue {
        return new IniValue('point', held([x, y]));
    }

    /** `@Invalid()`, no value, which Qt also writes for an empty list. */
    static invalid(): IniValue {
        return new IniValue('invalid');
    }

    /** `@Variant(…)` or `@DateTime(…)`, Qt's binary stream: the text it reads as. */
    static kept(text: string): IniValue {
        return new IniValue('kept', text);
    }

    /** The text of a `text` or a `kept` value; `undefined` for any other. */
    said(): string | undefined {
        return typeof this.#held === 'string' ? this.#held : undefined;
    }

    /** The bytes of a `bytes` value; `undefined` for any other. */
    bytes(): Uint8Array | undefined {
        return this.#held instanceof Uint8Array ? Uint8Array.from(this.#held) : undefined;
    }

    /** The items of a list; none for any other value. */
    items(): IniValue[] {
        return [...this.#items];
    }

    /** The numbers of a geometry, in the order Qt writes them; none for any other value. */
    numbers(): number[] {
        const held = this.#held;
        return held === undefined || typeof held === 'string' || held instanceof Uint8Array
            ? []
            : [...held];
    }
}

/**
 * The numbers of a geometry, each a whole number Qt holds in 32 bits, as the Rust crate does.
 *
 * @throws {RangeError} for any other
 */
function held(numbers: number[]): number[] {
    const fits = (number: number): boolean =>
        Number.isInteger(number) && number >= -2_147_483_648 && number <= 2_147_483_647;
    if (!numbers.every(fits)) {
        throw new RangeError('a number of a geometry is a whole number held in 32 bits');
    }
    return numbers.map((number) => number + 0);
}

/** @internal The key or the section name `written`, as Qt reads it. */
export function unescapedKey(written: string): string {
    let out = '';
    for (let at = 0; at < written.length;) {
        const unit = written.charAt(at++);
        if (unit === '\\') {
            out += '/';
            continue;
        }
        if (unit !== '%' || at === written.length) {
            out += unit;
            continue;
        }
        const wide = written[at] === 'U';
        const first = wide ? at + 1 : at;
        const digits = written.slice(first, first + (wide ? 4 : 2));
        if (/^[0-9a-fA-F]+$/u.test(digits) && digits.length === (wide ? 4 : 2)) {
            out += String.fromCharCode(Number.parseInt(digits, 16));
            at = first + digits.length;
        } else {
            out += '%';
        }
    }
    return wellFormed(out);
}

/** @internal The key or the section name `key`, as Qt writes it. */
export function escapedKey(key: string): string {
    let out = '';
    for (let at = 0; at < key.length; at++) {
        const unit = key.charCodeAt(at);
        const character = key.charAt(at);
        if (character === '/') {
            out += '\\';
        } else if (/^[A-Za-z0-9_.-]$/u.test(character)) {
            out += character;
        } else if (unit <= 0xff) {
            out += `%${hex(unit, 2)}`;
        } else {
            out += `%U${hex(unit, 4)}`;
        }
    }
    return out;
}

/** `unit` in upper-case hex, `width` digits at least. */
function hex(unit: number, width: number): string {
    return unit.toString(16).toUpperCase().padStart(width, '0');
}

/** @internal The value the text after a key's `=` says, as Qt reads it. */
export function unescaped(raw: string): IniValue {
    const [items, last] = itemsOf(raw);
    const value = typed(wellFormed(last));
    return items === undefined
        ? value
        : IniValue.list([...items.map((item) => typed(wellFormed(item))), value]);
}

/**
 * The items of a value, as `iniUnescapedStringList` reads them: those before the last, where a `,`
 * outside quotes makes them a list, and the last, which a value always has.
 */
function itemsOf(raw: string): [string[] | undefined, string] {
    const items: string[] = [];
    let item = '';
    let list = false;
    let quoted = false;
    let inQuotes = false;
    let at = skipSpaces(raw, 0);
    let keep = 0;
    while (at < raw.length) {
        const unit = raw.charAt(at++);
        if (unit === '\\') {
            if (at >= raw.length) {
                // A `\` that ends the value ends it with no spaces chopped.
                keep = item.length;
                break;
            }
            const [pushed, next] = escape(raw, at + 1, raw.charAt(at));
            item += pushed;
            at = next;
            keep = item.length;
        } else if (unit === '"') {
            quoted = true;
            inQuotes = !inQuotes;
            if (!inQuotes) {
                at = skipSpaces(raw, at);
            }
        } else if (unit === ',' && !inQuotes) {
            items.push(ended(item, quoted, keep));
            list = true;
            [item, quoted, keep] = ['', false, 0];
            at = skipSpaces(raw, at);
        } else {
            item += unit;
        }
    }
    return [list ? items : undefined, ended(item, quoted, keep)];
}

/** The item `item` ends as: as it is where it was quoted, else chopped back to `keep`. */
function ended(item: string, quoted: boolean, keep: number): string {
    return quoted ? item : chop(item, keep);
}

const NAMED: Readonly<Record<string, string>> = {
    a: '\x07',
    b: '\b',
    f: '\f',
    n: '\n',
    r: '\r',
    t: '\t',
    v: '\v',
    '"': '"',
    '?': '?',
    "'": "'",
    '\\': '\\',
};

/** What the escape `\` and `next` gives, with the unit after it at `at`, and where the text goes on. */
function escape(raw: string, at: number, next: string): [string, number] {
    const named = NAMED[next];
    if (named !== undefined) {
        return [named, at];
    }
    if (next === '\n' || next === '\r') {
        // A line end escaped goes on to the next line; `\r\n` and `\n\r` are one line end.
        const other = raw[at];
        const paired = (other === '\n' || other === '\r') && other !== next;
        return ['', paired ? at + 1 : at];
    }
    const octal = next >= '0' && next <= '7';
    if (next !== 'x' && !octal) {
        // Any other character after a `\` is dropped with it.
        return ['', at];
    }
    const radix = octal ? 8 : 16;
    let value = octal ? Number(next) : 0;
    let digits = octal ? 1 : 0;
    let digit = digitOf(raw[at], radix);
    while (digit !== undefined) {
        value = (value * radix + digit) & 0xffff;
        at += 1;
        digits += 1;
        digit = digitOf(raw[at], radix);
    }
    // `\x` with no digit after it gives nothing.
    return [digits > 0 ? String.fromCharCode(value) : '', at];
}

/** The value of the digit `character` in `radix`, or `undefined` where it is none. */
function digitOf(character: string | undefined, radix: number): number | undefined {
    const value = '0123456789abcdef'.indexOf((character ?? '').toLowerCase());
    return character?.length === 1 && value >= 0 && value < radix ? value : undefined;
}

function skipSpaces(raw: string, at: number): number {
    while (raw[at] === ' ' || raw[at] === '\t') {
        at += 1;
    }
    return at;
}

/** `item` with the spaces and tabs at its end gone, back to `keep` units, what an escape gave. */
function chop(item: string, keep: number): string {
    return item.slice(0, keep) + trimmedEnd(item.slice(keep), ' \t');
}

/** The value the item `text` is, as `stringToVariant` reads it. */
function typed(text: string): IniValue {
    if (text.startsWith('@') && text.endsWith(')')) {
        const inside = (prefix: string): string | undefined =>
            text.startsWith(prefix) ? text.slice(prefix.length, -1) : undefined;
        const bytes = inside('@ByteArray(');
        if (bytes !== undefined) {
            const units = Array.from({ length: bytes.length }, (_, at) => bytes.charCodeAt(at));
            return IniValue.bytes(Uint8Array.from(units, (unit) => (unit <= 0xff ? unit : 0x3f)));
        }
        const said = inside('@String(');
        if (said !== undefined) {
            return IniValue.text(said);
        }
        if (text.startsWith('@Variant(') || text.startsWith('@DateTime(')) {
            return IniValue.kept(text);
        }
        const geometry = geometryOf(text);
        if (geometry !== undefined) {
            return geometry;
        }
        if (text === '@Invalid()') {
            return IniValue.invalid();
        }
    }
    return IniValue.text(text.startsWith('@@') ? text.slice(1) : text);
}

/** Each geometry Qt writes, and how many numbers it holds. */
const GEOMETRIES = [
    ['@Rect(', 4],
    ['@Size(', 2],
    ['@Point(', 2],
] as const;

/** The `@Rect`, `@Size` or `@Point` the item `text` is, where it has as many numbers as it takes. */
function geometryOf(text: string): IniValue | undefined {
    const found = GEOMETRIES.find(([prefix]) => text.startsWith(prefix));
    if (found === undefined) {
        return undefined;
    }
    const [prefix, count] = found;
    const numbers = numbersOf(text.slice(prefix.length));
    const [a = 0, b = 0, c = 0, d = 0] = numbers;
    if (numbers.length !== count) {
        return undefined;
    }
    if (prefix === '@Rect(') {
        return IniValue.rect(a, b, c, d);
    }
    return prefix === '@Size(' ? IniValue.size(a, b) : IniValue.point(a, b);
}

/**
 * The numbers in `text`, what follows a `(`, as `splitArgs` parts them and `toInt` reads each: an
 * item ends at a space and at each `)`, and one that is no number is 0.
 */
function numbersOf(text: string): number[] {
    const numbers: number[] = [];
    let item = '';
    for (const character of text) {
        if (character === ')') {
            numbers.push(number(item));
        } else if (character === ' ') {
            numbers.push(number(item));
            item = '';
        } else {
            item += character;
        }
    }
    return numbers;
}

/** The number `item` says, as `QString::toInt` reads it; 0 for anything else. */
function number(item: string): number {
    // Unicode's white space, which `QChar::isSpace` takes as Rust's `trim` does.
    const said = trimmedWhite(item);
    if (!/^[+-]?\d+$/u.test(said)) {
        return 0;
    }
    // `-0` is 0, as an integer has no sign of its own for nothing.
    const value = Number(said) + 0;
    return value >= -2_147_483_648 && value <= 2_147_483_647 ? value : 0;
}

/** @internal `value` as Qt writes it after a key's `=`; `undefined` for a list within a list. */
export function escaped(value: IniValue): string | undefined {
    if (value.kind !== 'list') {
        return escapedString(spelled(value));
    }
    const items = value.items();
    if (items.length === 0) {
        return '@Invalid()';
    }
    if (items.some((item) => item.kind === 'list')) {
        return undefined;
    }
    return items.map((item) => escapedString(spelled(item))).join(', ');
}

/** The text Qt makes of a value that is no list, as `variantToString` makes it. */
function spelled(value: IniValue): string {
    const bytes = value.bytes();
    if (bytes !== undefined) {
        return `@ByteArray(${latin1(bytes)})`;
    }
    const said = value.said() ?? '';
    const numbers = value.numbers().join(' ');
    switch (value.kind) {
        case 'text':
            if (said.includes('\0')) {
                return `@String(${said})`;
            }
            return said.startsWith('@') ? `@${said}` : said;
        case 'kept':
            return said;
        case 'rect':
            return `@Rect(${numbers})`;
        case 'size':
            return `@Size(${numbers})`;
        case 'point':
            return `@Point(${numbers})`;
        default:
            return '@Invalid()';
    }
}

const ESCAPES: Readonly<Record<string, string>> = {
    '\x07': String.raw`\a`,
    '\b': String.raw`\b`,
    '\f': String.raw`\f`,
    '\n': String.raw`\n`,
    '\r': String.raw`\r`,
    '\t': String.raw`\t`,
    '\v': String.raw`\v`,
    '"': String.raw`\"`,
    '\\': String.raw`\\`,
};

/** `text` as `iniEscapedString` writes it. */
function escapedString(text: string): string {
    // A byte array and a binary stream are written a character a byte, each past ASCII as its code;
    // anything else as UTF-8.
    const codec = !['@ByteArray(', '@Variant(', '@DateTime('].some((prefix) =>
        text.startsWith(prefix),
    );
    let out = '';
    let digitEscaped = false;
    for (let at = 0; at < text.length; at++) {
        const unit = text.charCodeAt(at);
        const character = text.charAt(at);
        if (digitEscaped && /^[0-9a-fA-F]$/u.test(character)) {
            out += String.raw`\x` + unit.toString(16);
            continue;
        }
        digitEscaped = false;
        const named = ESCAPES[character];
        if (character === '\0') {
            out += String.raw`\0`;
            digitEscaped = true;
        } else if (named !== undefined) {
            out += named;
        } else if (unit <= 0x1f || (unit >= 0x7f && !codec)) {
            out += String.raw`\x` + unit.toString(16);
            digitEscaped = true;
        } else {
            out += character;
        }
    }
    const quotes = /[;,=]/u.test(text) || out.startsWith(' ') || out.endsWith(' ');
    return quotes ? `"${out}"` : out;
}

/**
 * The text whose characters are `bytes`, each the character of its code, as Qt takes a byte array's
 * bytes. It is made a slice at a time, as a call takes only so many arguments.
 */
function latin1(bytes: Uint8Array): string {
    let text = '';
    for (let at = 0; at < bytes.length; at += 8192) {
        text += String.fromCharCode(...bytes.subarray(at, at + 8192));
    }
    return text;
}

/** `text` with each unpaired surrogate read as U+FFFD. */
function wellFormed(text: string): string {
    return text.replace(/[\uD800-\uDFFF]/gu, '�');
}
