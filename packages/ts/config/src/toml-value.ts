// A value of a TOML file, read from what the file writes and written so that a TOML reader reads
// back exactly it, as the Rust crate's `toml::Value` is.

import { LEAST_I64, MOST_I64 } from '@nightworksio/lunarlight-bytes';

/** The kinds of a {@link TomlValue}, by the names every language gives them. */
export type TomlKind = 'text' | 'integer' | 'bool' | 'list';

/**
 * A value a TOML file holds, of a type every language reads the same way: text, an integer that
 * fits in 64 bits, a boolean, or a list of them.
 *
 * A float has no one spelling in every language, and a date or a time is held differently by each
 * reader, so neither is one: reading one answers nothing, and a caller that sets one writes it as
 * text. A setting may be a credential, so what it holds is kept where no inspection or
 * serialisation shows it.
 */
export class TomlValue {
    /** `text`, `integer`, `bool` or `list`. */
    readonly kind: TomlKind;
    /** What it holds: a list's items, each of which keeps what it holds to itself. */
    readonly #held: string | bigint | boolean | readonly TomlValue[];

    private constructor(kind: TomlKind, held: string | bigint | boolean | readonly TomlValue[]) {
        this.kind = kind;
        this.#held = held;
    }

    /** Text, of any of TOML's four kinds of string. */
    static text(text: string): TomlValue {
        return new TomlValue('text', text);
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

    /** Whether `other` is the same value: of the same kind, holding the same. */
    equals(other: TomlValue): boolean {
        const [mine, theirs] = [this.items(), other.items()];
        return (
            this.kind === other.kind &&
            (this.kind === 'list' || this.#held === other.#held) &&
            mine.length === theirs.length &&
            mine.every((item, index) => theirs[index]?.equals(item) === true)
        );
    }

    /**
     * @internal The value as TOML writes it: text in double quotes with its escapes, or in single
     * quotes where `literal` and nothing in it needs one, an integer in decimal, and an array's
     * items parted by `, `.
     *
     * A text written over one in single quotes keeps them where it can, as the author chose them,
     * which is why `literal` is asked. An item of a list is always in double quotes: a list is
     * written whole, with no item of it the author's.
     */
    written(literal: boolean): string {
        const held = this.#held;
        if (typeof held === 'string') {
            return literal && !/['\0-\b\n-\u001F\u007F]/u.test(held) ? `'${held}'` : quoted(held);
        }
        if (typeof held === 'object') {
            return `[${held.map((item) => item.written(false)).join(', ')}]`;
        }
        return String(held);
    }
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
 * where TOML 1.0 has one, and by its code otherwise, which every TOML reader reads.
 */
export function quoted(text: string): string {
    const escaped = text.replace(
        /["\\\0-\u001F\u007F]/gu,
        (character) =>
            SHORT[character] ??
            String.raw`\u00${character.charCodeAt(0).toString(16).toUpperCase().padStart(2, '0')}`,
    );
    return `"${escaped}"`;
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
