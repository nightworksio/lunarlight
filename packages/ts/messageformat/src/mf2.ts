// Reading MF2.
import { points } from '@nightworksio/lunarlight-bytes';

import { inName, isBidi, isSpace, item, nfc, point, startsName, width } from './chars.ts';
import { MessageError, Mistake } from './error.ts';
import { Reader } from './reader.ts';
import type {
    Attribute,
    Declaration,
    Expression,
    Markup,
    Operand,
    Pattern,
    Part,
    Select,
    Setting,
    Variant,
} from './tree.ts';

/** What a statement starts with, or the pattern after them. */
const STATEMENTS = ['.input', '.local', '.match', '{{'];

/** Reads a message: its declarations, what it says, and what is wrong with it. */
export function parseMf2(bytes: Uint8Array): [Declaration[], Pattern, MessageError[]] {
    const reader = new Reader(bytes);
    const mf2 = new Mf2(reader);
    let start = 0;
    // Past the end is a zero, which is no space.
    while (blank(point(bytes, start))) {
        start += width(item(bytes, start, 0));
    }
    const first = bytes[start];
    const complex = first === 0x2e || (first === 0x7b && bytes[start + 1] === 0x7b);
    const [declarations, pattern] = complex ? mf2.complex() : [[], mf2.pattern(false)];
    return [declarations, pattern, reader.errors];
}

function blank(code: number): boolean {
    return isSpace(code) || isBidi(code);
}

/** The error a mistake while reading is, which anything else thrown is not. */
export function mistaken(thrown: unknown): MessageError {
    if (thrown instanceof Mistake) {
        return thrown.error;
    }
    throw thrown;
}

class Mf2 {
    readonly #reader: Reader;

    constructor(reader: Reader) {
        this.#reader = reader;
    }

    /** A message that starts with declarations, or whose pattern is quoted. */
    complex(): [Declaration[], Pattern] {
        const declarations: Declaration[] = [];
        const reader = this.#reader;
        for (;;) {
            this.space();
            const start = reader.at;
            try {
                if (reader.eat('.input')) {
                    declarations.push(this.input(start));
                } else if (reader.eat('.local')) {
                    declarations.push(this.local(start));
                } else if (reader.eat('.match')) {
                    return [declarations, [this.matcher(start)]];
                } else if (reader.eat('{{')) {
                    const pattern = this.pattern(true);
                    this.space();
                    if (reader.peek() !== undefined) {
                        reader.errors.push(reader.expected('the end of the message').error);
                    }
                    return [declarations, pattern];
                } else {
                    throw reader.expected('a declaration, or a pattern in {{ and }}');
                }
            } catch (error) {
                reader.fail(mistaken(error));
                reader.resume(STATEMENTS);
                if (reader.peek() === undefined) {
                    return [declarations, []];
                }
            }
        }
    }

    input(start: number): Declaration {
        this.space();
        const value = this.braced();
        if (value.operand?.variable !== true) {
            throw new Mistake(
                new MessageError('syntax_error', value.start, value.end, 'a variable'),
            );
        }
        return { name: value.operand.value, value, input: true, start, end: this.#reader.at };
    }

    local(start: number): Declaration {
        if (!this.space()) {
            throw this.#reader.expected('white space');
        }
        this.#reader.need('$', 'a variable');
        const name = this.name();
        this.space();
        this.#reader.need('=', '=');
        this.space();
        const value = this.braced();
        return { name, value, input: false, start, end: this.#reader.at };
    }

    braced(): Expression {
        const start = this.#reader.at;
        this.#reader.need('{', 'an expression in { and }');
        this.space();
        return this.expression(start);
    }

    matcher(start: number): Select {
        const reader = this.#reader;
        const selectors: Expression[] = [];
        let spaced = this.space();
        while (spaced && reader.peek() === 0x24) {
            const at = reader.at;
            reader.next();
            const name = this.name();
            selectors.push({
                type: 'expression',
                operand: { value: name, variable: true },
                function: undefined,
                attributes: [],
                start: at,
                end: reader.at,
            });
            spaced = this.space();
        }
        if (selectors.length === 0) {
            throw reader.expected('white space and a variable');
        }
        if (!spaced) {
            throw reader.expected('white space and a variant');
        }
        const variants: Variant[] = [];
        for (;;) {
            try {
                variants.push(this.variant());
            } catch (error) {
                // The pattern of keys that cannot be read is read next, as a variant with none: a
                // message with an error is not written, so no variant of it is ever chosen.
                reader.fail(mistaken(error));
                reader.resume(['{{']);
            }
            this.space();
            if (reader.peek() === undefined) {
                return { type: 'select', selectors, variants, start, end: reader.at };
            }
        }
    }

    variant(): Variant {
        const reader = this.#reader;
        const start = reader.at;
        const keys: (string | undefined)[] = [];
        let spaced = true;
        while (!reader.eat('{{')) {
            if (!spaced) {
                throw reader.expected('white space, or a pattern in {{ and }}');
            }
            keys.push(reader.eat('*') ? undefined : nfc(this.literal()));
            spaced = this.space();
        }
        const pattern = this.pattern(true);
        return { keys, pattern, start, end: reader.at };
    }

    /** What a message says, to its end or to the `}}` of a `quoted` one. */
    pattern(quoted: boolean): Part[] {
        const reader = this.#reader;
        const pattern: Part[] = [];
        for (;;) {
            let start = reader.at;
            const text = this.text();
            if (start < reader.at) {
                pattern.push({ type: 'text', text, start, end: reader.at });
            }
            start = reader.at;
            if (quoted && reader.eat('}}')) {
                return pattern;
            }
            const next = reader.next();
            if (next === 0x7b) {
                this.#placeholderOf(pattern, start);
            } else if (next !== undefined) {
                reader.errors.push(
                    new MessageError(
                        'syntax_error',
                        start,
                        reader.at,
                        String.raw`a \ before this character, or another character`,
                    ),
                );
            } else {
                if (quoted) {
                    reader.errors.push(reader.expected('}}').error);
                }
                return pattern;
            }
        }
    }

    /** Adds the placeholder after a `{` at `start` to `pattern`, or goes on past a mistake in it. */
    #placeholderOf(pattern: Part[], start: number): void {
        const reader = this.#reader;
        try {
            pattern.push(this.placeholder(start));
        } catch (error) {
            reader.fail(mistaken(error));
            reader.resume(['{', '}']);
            reader.eat('}');
        }
    }

    /** Text, to the next character that is not. */
    text(): string {
        let text = '';
        for (;;) {
            text += this.#reader.take(
                (next) => next !== 0x00 && next !== 0x5c && next !== 0x7b && next !== 0x7d,
            );
            const escaped = this.escaped();
            if (escaped === undefined) {
                return text;
            }
            text += escaped;
        }
    }

    /** A character that is written with a `\` before it. */
    escaped(): string | undefined {
        const reader = this.#reader;
        const next = reader.bytes[reader.at + 1];
        if (
            !reader.sees('\\') ||
            (next !== 0x5c && next !== 0x7b && next !== 0x7c && next !== 0x7d)
        ) {
            return undefined;
        }
        reader.at += 2;
        return String.fromCodePoint(next);
    }

    /** What is after a `{`, with its `}`. */
    placeholder(start: number): Expression | Markup {
        this.space();
        if (this.#reader.eat('#')) {
            return this.markup(start, 'open');
        }
        if (this.#reader.eat('/')) {
            return this.markup(start, 'close');
        }
        return this.expression(start);
    }

    markup(start: number, kind: 'open' | 'close'): Markup {
        const name = this.identifier();
        const options = this.options();
        const attributes = this.attributes();
        this.space();
        const alone = kind === 'open' && this.#reader.eat('/');
        this.#reader.need('}', '}');
        return {
            type: 'markup',
            kind: alone ? 'standalone' : kind,
            name,
            options,
            attributes,
            start,
            end: this.#reader.at,
        };
    }

    expression(start: number): Expression {
        const reader = this.#reader;
        const next = reader.peek();
        let operand: Operand | undefined;
        if (next === 0x24) {
            operand = this.variable();
        } else if (next !== 0x3a) {
            operand = { value: this.literal(), variable: false };
        }
        let annotation = undefined;
        if (operand === undefined || this.afterSpace((code) => code === 0x3a)) {
            // The `:` is next, either way.
            reader.next();
            const name = this.identifier();
            annotation = { name, options: this.options() };
        }
        const attributes = this.attributes();
        this.space();
        reader.need('}', '}');
        return {
            type: 'expression',
            operand,
            function: annotation,
            attributes,
            start,
            end: reader.at,
        };
    }

    variable(): Operand {
        this.#reader.next();
        return { value: this.name(), variable: true };
    }

    options(): Setting[] {
        const options: Setting[] = [];
        while (this.afterSpace(startsName)) {
            const start = this.#reader.at;
            const name = this.identifier();
            this.space();
            this.#reader.need('=', '=');
            this.space();
            const value: Operand = this.#reader.eat('$')
                ? { value: this.name(), variable: true }
                : { value: this.literal(), variable: false };
            options.push({ name, value, start, end: this.#reader.at });
        }
        return options;
    }

    attributes(): Attribute[] {
        const reader = this.#reader;
        const attributes: Attribute[] = [];
        while (this.afterSpace((code) => code === 0x40)) {
            reader.next();
            const name = this.identifier();
            const before = reader.at;
            this.space();
            let value = undefined;
            if (reader.eat('=')) {
                this.space();
                value = this.literal();
            } else {
                reader.at = before;
            }
            attributes.push({ name, value });
        }
        return attributes;
    }

    identifier(): string {
        const name = this.name();
        if (this.#reader.eat(':')) {
            return `${name}:${this.name()}`;
        }
        return name;
    }

    /** A name, which may have one mark of direction before it and after it. */
    name(): string {
        this.bidi();
        const next = this.#reader.peek();
        if (next === undefined || !startsName(next)) {
            throw this.#reader.expected('a name');
        }
        const name = this.#reader.take(inName);
        this.bidi();
        return nfc(name);
    }

    bidi(): void {
        const next = this.#reader.peek();
        if (next !== undefined && isBidi(next)) {
            this.#reader.next();
        }
    }

    /** A value, with or without its quotes. */
    literal(): string {
        const reader = this.#reader;
        if (!reader.eat('|')) {
            const literal = reader.take(inName);
            if (literal === '') {
                throw reader.expected('a value');
            }
            return literal;
        }
        let literal = '';
        for (;;) {
            literal += reader.take((next) => next !== 0x00 && next !== 0x5c && next !== 0x7c);
            if (reader.eat('|')) {
                return literal;
            }
            const escaped = this.escaped();
            if (escaped === undefined) {
                throw reader.expected('the | after a value');
            }
            literal += escaped;
        }
    }

    /** Passes over white space and marks of direction, and answers whether there was white space. */
    space(): boolean {
        return points(this.#reader.take(blank)).some(isSpace);
    }

    /** Passes over white space when there is some and a `wanted` character is after it. */
    afterSpace(wanted: (code: number) => boolean): boolean {
        const before = this.#reader.at;
        let found = false;
        if (this.space()) {
            const next = this.#reader.peek();
            found = next !== undefined && wanted(next);
        }
        if (!found) {
            this.#reader.at = before;
        }
        return found;
    }
}
