// A pattern read as ECMA-262 reads one with the `u` flag, in the part this reader takes, as the
// Rust crate reads it.
//
// The `u` flag is what JSON Schema asks for, and it is the stricter grammar: a `{` that starts no
// count, an escape of a letter that means nothing and a `]` on its own are mistakes rather than
// characters, so a pattern means one thing or is refused. Lookaround, backreferences, named
// backreferences and Unicode properties are refused too: each needs a machine that is not linear in
// the text, or tables this reader does not carry.

import { append } from '@nightworksio/lunarlight-shared';

import { type Assertion, Class, type Range } from './class.ts';

/**
 * The most groups open within each other. The pattern is read a call for each, so this bounds the
 * stack, and no pattern written for a value nests deeper.
 */
export const MOST_GROUPS = 64;

/** The largest count of repetitions read, as the Rust crate holds one in 32 bits. */
const MOST_COUNT = 0xff_ff_ff_ff;

/** A pattern, read. */
export type Read =
    | { readonly kind: 'empty' }
    | { readonly kind: 'class'; readonly class: Class }
    | { readonly kind: 'assert'; readonly assertion: Assertion }
    | { readonly kind: 'concat'; readonly nodes: readonly Read[] }
    | { readonly kind: 'alternate'; readonly nodes: readonly Read[] }
    | {
          readonly kind: 'repeat';
          readonly node: Read;
          readonly least: number;
          /** Any number where it is nothing. */
          readonly most: number | undefined;
      };

/** A pattern that is not taken: not a regular expression, or one that uses a part not taken. */
export class Untaken extends Error {}

/**
 * The characters ECMA-262 calls syntax characters, which an escape writes as themselves, with
 * `/`.
 */
const SYNTAX = String.raw`^$\.*+?()[]{}|/`;

/** `pattern`, read; {@link Untaken} where it is not taken. */
export function parse(pattern: string): Read {
    const reader = new Reader(pattern);
    const node = reader.disjunction();
    if (!reader.done()) {
        throw new Untaken();
    }
    return node;
}

/** A character of a class, or a set of them that `\d` and its kind name. */
type Atom = { readonly one: number } | { readonly set: Class };

// Each tests one character the reader took, which is never empty.
const isAsciiLetter = (one: string | undefined): boolean =>
    one !== undefined && /[A-Za-z]/.test(one);
const isAsciiDigit = (one: string | undefined): boolean => one !== undefined && /\d/.test(one);

/** The code point of `one`, a character the reader took, which is never empty. */
function codeOf(one: string): number {
    return Number(one.codePointAt(0));
}

/** The value of `one` as a digit of `radix`, ten or sixteen. */
function digit(one: string | undefined, radix: number): number | undefined {
    if (one === undefined || !/[0-9A-Fa-f]/.test(one)) {
        return undefined;
    }
    const value = Number.parseInt(one, 16);
    return value < radix ? value : undefined;
}

/** Where the reading is: each character a code point, as the `u` flag reads them. */
class Reader {
    readonly #chars: readonly string[];
    #at = 0;
    #groups = 0;

    constructor(pattern: string) {
        this.#chars = Array.from(pattern);
    }

    done(): boolean {
        return this.#at >= this.#chars.length;
    }

    #peek(): string | undefined {
        return this.#chars[this.#at];
    }

    #peekSecond(): string | undefined {
        return this.#chars[this.#at + 1];
    }

    /** The character here, passed; nothing past the end, which every caller refuses. */
    #next(): string | undefined {
        const found = this.#peek();
        this.#at += 1;
        return found;
    }

    #eat(wanted: string): boolean {
        if (this.#peek() === wanted) {
            this.#at += 1;
            return true;
        }
        return false;
    }

    /** Alternatives between `|`. */
    disjunction(): Read {
        const alternatives = [this.#alternative()];
        while (this.#eat('|')) {
            alternatives.push(this.#alternative());
        }
        const [only] = alternatives;
        return alternatives.length === 1 && only !== undefined
            ? only
            : { kind: 'alternate', nodes: alternatives };
    }

    /** Terms one after the other, up to a `|`, a `)` or the end. */
    #alternative(): Read {
        const terms: Read[] = [];
        for (let next = this.#peek(); next !== undefined; next = this.#peek()) {
            if (next === '|' || next === ')') {
                break;
            }
            this.#at += 1;
            terms.push(this.#term(next));
        }
        const [only] = terms;
        if (only === undefined) {
            return { kind: 'empty' };
        }
        return terms.length === 1 ? only : { kind: 'concat', nodes: terms };
    }

    /** An assertion, or an atom and the count it is repeated by, from `first`, which is read. */
    #term(first: string): Read {
        let atom: Read;
        switch (first) {
            case '^':
                return this.#unrepeated('start');
            case '$':
                return this.#unrepeated('end');
            case '\\': {
                const after = this.#peek();
                if (after === 'b' || after === 'B') {
                    this.#at += 1;
                    return this.#unrepeated(after === 'b' ? 'word' : 'not_word');
                }
                const escaped = this.#atomEscape();
                const set = 'one' in escaped ? Class.one(escaped.one) : escaped.set;
                atom = { kind: 'class', class: set };
                break;
            }
            case '(':
                atom = this.#group();
                break;
            case '.':
                atom = { kind: 'class', class: Class.dot() };
                break;
            case '[':
                atom = { kind: 'class', class: this.#class() };
                break;
            case '*':
            case '+':
            case '?':
            case '{':
            case '}':
            case ']':
                throw new Untaken();
            default:
                atom = { kind: 'class', class: Class.one(codeOf(first)) };
        }
        return this.#repeated(atom);
    }

    /**
     * An assertion, which nothing may repeat: a count after it is read as a term of its own, which
     * a count never starts.
     */
    #unrepeated(assertion: Assertion): Read {
        return { kind: 'assert', assertion };
    }

    /** `atom` with the count after it, if one follows. */
    #repeated(atom: Read): Read {
        let least: number;
        let most: number | undefined;
        switch (this.#peek()) {
            case '*':
                [least, most] = [0, undefined];
                break;
            case '+':
                [least, most] = [1, undefined];
                break;
            case '?':
                [least, most] = [0, 1];
                break;
            case '{': {
                this.#at += 1;
                const counted = this.#count();
                if (counted === undefined) {
                    throw new Untaken();
                }
                least = counted;
                if (this.#eat(',')) {
                    // No digit after the comma is any number, where the `}` follows.
                    most = this.#count();
                } else {
                    most = least;
                }
                if (this.#peek() !== '}' || (most !== undefined && most < least)) {
                    throw new Untaken();
                }
                break;
            }
            default:
                return atom;
        }
        this.#at += 1;
        // A lazy count matches the same texts as a greedy one, and only whether the text matches
        // is asked.
        this.#eat('?');
        return { kind: 'repeat', node: atom, least, most };
    }

    /** Decimal digits, held at the largest a count is where they pass it. */
    #count(): number | undefined {
        let value: number | undefined;
        let found = digit(this.#peek(), 10);
        while (found !== undefined) {
            this.#at += 1;
            value = Math.min((value ?? 0) * 10 + found, MOST_COUNT);
            found = digit(this.#peek(), 10);
        }
        return value;
    }

    /**
     * A group, after its `(`: one that captures, one that does not, or a named one, each read
     * alike, since nothing is captured.
     */
    #group(): Read {
        if (this.#eat('?')) {
            const kind = this.#next();
            // A lookbehind's `=` or `!` starts no name, and is refused there.
            if (kind === '<') {
                this.#groupName();
            } else if (kind !== ':') {
                throw new Untaken();
            }
        }
        if (this.#groups >= MOST_GROUPS) {
            throw new Untaken();
        }
        this.#groups += 1;
        const inner = this.disjunction();
        this.#groups -= 1;
        if (!this.#eat(')')) {
            throw new Untaken();
        }
        return inner;
    }

    /** A group's name and the `>` after it: an ASCII letter, `_` or `$`, then those or digits. */
    #groupName(): void {
        const starts = (one: string | undefined): boolean =>
            isAsciiLetter(one) || one === '_' || one === '$';
        if (!starts(this.#peek())) {
            throw new Untaken();
        }
        while (starts(this.#peek()) || isAsciiDigit(this.#peek())) {
            this.#at += 1;
        }
        if (!this.#eat('>')) {
            throw new Untaken();
        }
    }

    /** An escape outside a class, after its `\`, but `\b` and `\B`. */
    #atomEscape(): Atom {
        const escaped = this.#next();
        if (escaped === undefined) {
            throw new Untaken();
        }
        const set = Class.escaped(escaped);
        if (set !== undefined) {
            return { set };
        }
        // A backreference, a named one and a Unicode property are refused there, as escapes of
        // nothing.
        return { one: this.#characterEscape(escaped) };
    }

    /** The character an escape names, after its `\`, which is not a class of them. */
    #characterEscape(escaped: string): number {
        switch (escaped) {
            case 'f':
                return 0x0c;
            case 'n':
                return 0x0a;
            case 'r':
                return 0x0d;
            case 't':
                return 0x09;
            case 'v':
                return 0x0b;
            case 'c': {
                const letter = this.#next();
                if (letter === undefined || !isAsciiLetter(letter)) {
                    throw new Untaken();
                }
                return codeOf(letter) % 32;
            }
            case 'x':
                return this.#hex(2);
            case 'u':
                return this.#unicode();
            default:
                if (escaped === '0' && !isAsciiDigit(this.#peek())) {
                    return 0;
                }
                if (SYNTAX.includes(escaped)) {
                    return codeOf(escaped);
                }
                throw new Untaken();
        }
    }

    /** Exactly `digits` hexadecimal digits. */
    #hex(digits: number): number {
        const value = this.#digits(digits);
        if (value === undefined) {
            throw new Untaken();
        }
        return value;
    }

    /** Exactly `count` hexadecimal digits, or nothing where they are not. */
    #digits(count: number): number | undefined {
        let value = 0;
        for (let left = count; left > 0; left -= 1) {
            const found = digit(this.#next(), 16);
            if (found === undefined) {
                return undefined;
            }
            value = value * 16 + found;
        }
        return value;
    }

    /**
     * What follows `\u`: four hexadecimal digits, two such escapes that are a surrogate pair, read
     * as the one character they write, or digits in braces up to U+10FFFF.
     */
    #unicode(): number {
        if (this.#eat('{')) {
            let value = 0;
            let any = false;
            let found = digit(this.#peek(), 16);
            while (found !== undefined) {
                this.#at += 1;
                value = Math.min(value * 16 + found, MOST_COUNT);
                any = true;
                found = digit(this.#peek(), 16);
            }
            if (!any || value > 0x10_ff_ff || !this.#eat('}')) {
                throw new Untaken();
            }
            return value;
        }
        const high = this.#hex(4);
        const paired = this.#peek() === '\\' && this.#peekSecond() === 'u';
        if (high >= 0xd800 && high < 0xdc00 && paired) {
            const back = this.#at;
            this.#at += 2;
            const low = this.#digits(4);
            if (low !== undefined && low >= 0xdc00 && low < 0xe000) {
                return 0x1_00_00 + (high - 0xd800) * 0x400 + (low - 0xdc00);
            }
            this.#at = back;
        }
        return high;
    }

    /** A class, after its `[`. */
    #class(): Class {
        const negated = this.#eat('^');
        const ranges: Range[] = [];
        for (;;) {
            const first = this.#next();
            if (first === undefined) {
                throw new Untaken();
            }
            if (first === ']') {
                break;
            }
            const atom = this.#classAtom(first);
            const second = this.#peekSecond();
            if (this.#peek() === '-' && second !== undefined && second !== ']') {
                this.#at += 2;
                const upTo = this.#classAtom(second);
                if (!('one' in atom) || !('one' in upTo) || atom.one > upTo.one) {
                    throw new Untaken();
                }
                ranges.push([atom.one, upTo.one]);
            } else if ('one' in atom) {
                ranges.push([atom.one, atom.one]);
            } else {
                append(ranges, atom.set.ranges);
            }
        }
        const set = Class.of(ranges);
        return negated ? set.complement() : set;
    }

    /** One character of a class, or a set an escape names. */
    #classAtom(first: string): Atom {
        if (first !== '\\') {
            return { one: codeOf(first) };
        }
        const escaped = this.#next();
        if (escaped === undefined) {
            throw new Untaken();
        }
        const set = Class.escaped(escaped);
        if (set !== undefined) {
            return { set };
        }
        if (escaped === 'b') {
            return { one: 0x08 };
        }
        if (escaped === '-') {
            return { one: 0x2d };
        }
        // `\B`, a backreference and a Unicode property are refused there, as escapes of nothing.
        return { one: this.#characterEscape(escaped) };
    }
}
