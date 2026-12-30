// Reading MF1, as ICU reads it.
//
// What it asks for is written in the tree as the functions of MF2 that do it, so nothing after
// this has to know which of the two it was.
import { byteLength, isWhite, lower, trimmedWhite } from '@nightworksio/lunarlight-bytes';

import { inName, isDigit, nfc } from './chars.ts';
import { Decimal } from './decimal.ts';
import { MOST_DEPTH } from './bounds.ts';
import { type Expected, MessageError, Mistake } from './error.ts';
import { mistaken } from './mf2.ts';
import { Reader } from './reader.ts';
import {
    type Annotation,
    type Expression,
    type Part,
    type Select,
    type Variant,
    moved,
} from './tree.ts';

/** Reads what a message says, and what is wrong with it. */
export function parseMf1(bytes: Uint8Array): [Part[], MessageError[]] {
    const reader = new Reader(bytes);
    const pattern = new Mf1(reader).message(0, undefined);
    return [pattern, reader.errors];
}

/** Whether it may be in the name of an argument, a type or a case, which has no punctuation but `_`. */
function inWord(code: number): boolean {
    return inName(code) && code !== 0x2b && code !== 0x2d && code !== 0x2e;
}

function isBlank(code: number): boolean {
    return isWhite(String.fromCodePoint(code)) || code === 0x200e || code === 0x200f;
}

/** What formats a value of this type in this style. */
function formatted(kind: string, style: string, start: number, end: number): Annotation {
    const [name, options] = FORMATS[`${kind},${style}`] ?? [`icu:${kind}`, { style }];
    return annotation(name, options, start, end);
}

/**
 * The function of MF2 that formats a value of a type in a style, with the options that choose the
 * length of a date or the precision of a time.
 */
const FORMATS: Readonly<Record<string, readonly [string, Readonly<Record<string, string>>]>> = {
    'number,': ['number', {}],
    'number,integer': ['integer', {}],
    'number,percent': ['percent', {}],
    'date,': ['date', {}],
    'date,medium': ['date', {}],
    'date,short': ['date', { length: 'short' }],
    'date,long': ['date', { length: 'long' }],
    'date,full': ['date', { fields: 'year-month-day-weekday', length: 'long' }],
    'time,': ['time', { precision: 'second' }],
    'time,medium': ['time', { precision: 'second' }],
    'time,short': ['time', {}],
};

function annotation(
    name: string,
    options: Readonly<Record<string, string>>,
    start: number,
    end: number,
): Annotation {
    return {
        name,
        options: Object.entries(options).map(([option, value]) => ({
            name: option,
            value: { value, variable: false },
            start,
            end,
        })),
    };
}

function expression(
    name: string,
    called: Annotation | undefined,
    start: number,
    end: number,
): Expression {
    return {
        type: 'expression',
        operand: { value: name, variable: true },
        function: called,
        attributes: [],
        start,
        end,
    };
}

/**
 * What the variants of an argument are chosen by: with an offset there are two, the value itself
 * for `=1` and the value less the offset for a category. And what `#` is in the variants of a
 * plural.
 */
function cases(
    name: string,
    kind: string,
    offset: number,
    start: number,
    end: number,
): [Expression[], Expression | undefined] {
    const ordinal: Record<string, string> = kind === 'selectordinal' ? { select: 'ordinal' } : {};
    if (kind === 'select') {
        return [[by(name, 'string', {}, start, end)], undefined];
    }
    const plain = by(name, 'number', {}, start, end);
    if (offset === 0) {
        return [[by(name, 'number', ordinal, start, end)], plain];
    }
    const subtract = { subtract: String(offset) };
    return [
        [
            by(name, 'number', { select: 'exact' }, start, end),
            by(name, 'offset', { ...subtract, ...ordinal }, start, end),
        ],
        by(name, 'offset', subtract, start, end),
    ];
}

/** The argument `name`, through the function `called` with `options`. */
function by(
    name: string,
    called: string,
    options: Readonly<Record<string, string>>,
    start: number,
    end: number,
): Expression {
    return expression(name, annotation(called, options, start, end), start, end);
}

class Mf1 {
    readonly #reader: Reader;

    constructor(reader: Reader) {
        this.#reader = reader;
    }

    /** A message within `depth` others. A `hash` is what `#` is in it. */
    message(depth: number, hash: Expression | undefined): Part[] {
        const reader = this.#reader;
        const pattern: Part[] = [];
        for (;;) {
            let start = reader.at;
            const text = this.words(depth, hash !== undefined);
            if (start < reader.at) {
                pattern.push({ type: 'text', text, start, end: reader.at });
            }
            start = reader.at;
            if (reader.eat('{')) {
                try {
                    pattern.push(this.argument(start, depth));
                } catch (error) {
                    reader.fail(mistaken(error));
                    this.leave();
                }
            } else if (hash !== undefined && reader.eat('#')) {
                pattern.push(moved(hash, start, reader.at));
            } else {
                return pattern;
            }
        }
    }

    /**
     * Text, to the next character that is not. An apostrophe makes text of the characters after it
     * when the first of them would not be, and is itself text otherwise.
     */
    words(depth: number, hash: boolean): string {
        const reader = this.#reader;
        const isSyntax = (next: number): boolean =>
            next === 0x7b || next === 0x7d || (hash && next === 0x23);
        const quote = (next: number): boolean => next !== 0x27;
        let text = '';
        for (;;) {
            text += reader.take(
                (next) => next !== 0x27 && (!isSyntax(next) || (next === 0x7d && depth === 0)),
            );
            if (!reader.eat("'")) {
                return text;
            }
            const next = reader.peek();
            if (next !== undefined && isSyntax(next)) {
                text += reader.take(quote);
                while (reader.eat("''")) {
                    text += "'" + reader.take(quote);
                }
                reader.eat("'");
            } else {
                reader.eat("'");
                text += "'";
            }
        }
    }

    /** Goes on after the `}` of the argument this is in. */
    leave(): void {
        let within = 1;
        while (within > 0) {
            const next = this.#reader.next();
            if (next === undefined) {
                return;
            }
            if (next === 0x7b) {
                within += 1;
            } else if (next === 0x7d) {
                within -= 1;
            }
        }
    }

    /** What is after a `{`, with its `}`. */
    argument(start: number, depth: number): Expression | Select {
        const reader = this.#reader;
        const name = nfc(this.word('argument_name'));
        if (reader.eat('}')) {
            return expression(name, undefined, start, reader.at);
        }
        reader.need(',', 'comma_or_close');
        this.blank();
        const named = reader.at;
        const kind = lower(this.word('type'));
        if (kind === 'plural' || kind === 'selectordinal' || kind === 'select') {
            reader.need(',', 'comma_and_cases');
            return this.select(start, name, kind, depth);
        }
        if (kind === 'choice') {
            throw new Mistake(
                new MessageError(
                    'syntax_error',
                    named,
                    named + byteLength(kind),
                    'plural_or_select',
                ),
            );
        }
        const style = reader.eat(',') ? this.style() : '';
        reader.need('}', 'comma_or_close');
        return expression(name, formatted(kind, style, start, reader.at), start, reader.at);
    }

    /** The style of a type, to the `}` of its argument. It may have braces and quoted text of its own. */
    style(): string {
        const reader = this.#reader;
        const start = reader.at;
        let quoted = false;
        let within = 0;
        for (let next = reader.peek(); next !== undefined; next = reader.peek()) {
            if (next === 0x27) {
                quoted = !quoted;
            } else if (next === 0x7b && !quoted) {
                within++;
            } else if (next === 0x7d && !quoted) {
                if (within === 0) {
                    break;
                }
                within--;
            }
            reader.next();
        }
        return trimmedWhite(reader.text(start, reader.at));
    }

    /** A word, and the white space around it. */
    word(expected: Expected): string {
        this.blank();
        const word = this.#reader.take(inWord);
        if (word === '') {
            throw this.#reader.expected(expected);
        }
        this.blank();
        return word;
    }

    blank(): void {
        this.#reader.take(isBlank);
    }

    select(start: number, name: string, kind: string, depth: number): Select {
        const reader = this.#reader;
        this.blank();
        const numeric = kind !== 'select';
        let offset = 0;
        if (numeric && reader.eat('offset:')) {
            this.blank();
            const error = reader.expected('number_under_hundred');
            const digits = reader.take(isDigit);
            if (digits === '' || digits.replace(/^0+/, '').length > 2) {
                throw error;
            }
            offset = Number(digits);
        }
        const [selectors, hash] = cases(name, kind, offset, start, reader.at);
        const variants: Variant[] = [];
        this.blank();
        while (!reader.eat('}')) {
            variants.push(this.case(selectors.length, hash, numeric, depth));
            this.blank();
        }
        return { type: 'select', selectors, variants, start, end: reader.at };
    }

    case(
        selectors: number,
        hash: Expression | undefined,
        numeric: boolean,
        depth: number,
    ): Variant {
        const reader = this.#reader;
        const start = reader.at;
        const exact = numeric && reader.eat('=');
        let key: string | undefined;
        if (exact) {
            const error = reader.expected('number');
            const number = reader.take((next) => isDigit(next) || next === 0x2d || next === 0x2e);
            const read = Decimal.number(number);
            if (read === undefined) {
                throw error;
            }
            key = read.shortest();
            this.blank();
        } else {
            const word = this.word('case_or_close');
            key = word === 'other' ? undefined : nfc(word);
        }
        if (depth === MOST_DEPTH) {
            throw new Mistake(new MessageError('too_deep', start, reader.at));
        }
        reader.need('{', 'nested');
        const pattern = this.message(depth + 1, hash);
        reader.need('}', 'close');
        let keys = [key];
        if (selectors !== 1) {
            keys = exact ? [key, undefined] : [undefined, key];
        }
        return { keys, pattern, start, end: reader.at };
    }
}
