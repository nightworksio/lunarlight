// The values a message is given, and the application's own functions.
import { byBytes } from '@nightworksio/lunarlight-bytes';
import type { Direction, Tag } from '@nightworksio/lunarlight-locale';

import { whole } from './chars.ts';
import { Decimal } from './decimal.ts';
import { type ErrorKind, isFunctionKind } from './error.ts';
import { MessageNumber } from './number.ts';

/**
 * A value a message is given: a `number`, a `bigint` or a {@link MessageNumber} is a number, a
 * string is text, and a list of strings is a list.
 */
export type Value = number | bigint | string | MessageNumber | readonly string[];

/** Which way a text is read: the locale package's, which says it of a language as well. */
export type { Direction };

/**
 * A kind of error a function may answer with: any but `syntax_error`, which is the reader's alone,
 * and `too_many_calls`, which is the formatter's.
 */
export type FunctionErrorKind = Exclude<ErrorKind, 'syntax_error' | 'too_many_calls'>;

/** A value as a function is given it: what the function before it resolved to. */
export interface Operand {
    /** Text, a number or a list. */
    readonly value: string | MessageNumber | readonly string[];
    /** The options it was resolved with, which another function is given with it, by name in order. */
    readonly options: Readonly<Record<string, string>>;
    /** How it is written, where it can be. */
    readonly text: string | undefined;
    /** Why it cannot be written, where it cannot. */
    readonly textError: FunctionErrorKind | undefined;
    /** The keys of the variants it chooses, best first, where anything can be chosen by it. */
    readonly chooses: readonly string[] | undefined;
    /** Which way it is read, where that is known. */
    readonly direction: Direction | undefined;
    /** What is wrong, though there is an answer. */
    readonly errors: readonly FunctionErrorKind[];
}

/** What a function of the application's is called with. */
export interface Call {
    /** The locale the message is written for. */
    readonly locale: string;
    /** What the function before it resolved to, where there is a value. */
    readonly operand: Operand | undefined;
    /** Its options that have a value, by name in order. */
    readonly options: Readonly<Record<string, string>>;
    /** The names of the options whose value is a variable's, in order. */
    readonly variable: readonly string[];
}

/**
 * What a function of the application's resolved to: `value` and `text` at least, and `textError`
 * in place of `text` where it cannot be written.
 */
export interface Answer {
    readonly value: Value;
    readonly text?: string;
    readonly textError?: FunctionErrorKind;
    readonly options?: Readonly<Record<string, string>>;
    readonly chooses?: readonly string[];
    readonly direction?: Direction;
    readonly errors?: readonly FunctionErrorKind[];
}

/**
 * The application's own functions: one function, given the name of the function and what it is
 * called with. It answers nothing where it has no function of that name, the kind of an error
 * where the function refuses, and else what the function resolved to. Its names should have a
 * namespace, as in `shop:price`.
 */
export type Functions = (name: string, call: Call) => Answer | FunctionErrorKind | null | undefined;

/** A value as a message holds it once it is given: text, a number, or a list. */
export type Held = string | Decimal | readonly string[];

/**
 * How a value is written, or nothing where it only chooses: or in its place the error of a value
 * that cannot be written.
 */
export type Written =
    | { readonly text: string; readonly textError?: undefined }
    | { readonly text?: undefined; readonly textError: FunctionErrorKind };

/** A value, and what it is as a part of a message. */
export type Resolved = Written & Resolving;

/** A value, and what it is as a part of a message beside how it is written. */
export interface Resolving {
    /** The value another function is given: text, a number, or a list. */
    readonly value: Held;
    /** The options another function is given with it, in the order of their names. */
    readonly options?: ReadonlyMap<string, string>;
    /** The keys of the variants it chooses, best first, and none for a value nothing can be chosen by. */
    readonly chooses?: readonly string[] | undefined;
    /** `ltr` or `rtl`, when it is known which way the text is read. */
    readonly direction?: Direction | undefined;
    /** What is wrong, though there is an answer. */
    readonly errors?: readonly FunctionErrorKind[];
}

/** What a function is given, within the engine. */
export interface Called {
    readonly locale: Tag;
    readonly operand: Resolved | undefined;
    /** Its options, in the order of their names. */
    readonly options: ReadonlyMap<string, string>;
    /** The names of the options that have the value of a variable, in order. */
    readonly variable: readonly string[];
}

/** A list, as it is written where nothing says how: with commas, as no locale's data is here. */
export function listed(items: readonly string[]): string {
    return items.join(', ');
}

/** A number no decimal holds, as Rust writes it: `NaN`, `inf` or `-inf`. */
function unread(value: number): string {
    if (Number.isNaN(value)) {
        return 'NaN';
    }
    return value === Infinity ? 'inf' : '-inf';
}

/**
 * A value as a message is given it.
 *
 * @throws TypeError|RangeError where it is none a message takes
 */
export function given(value: unknown): Held {
    if (typeof value === 'number') {
        const number = Decimal.float(value);
        if (number === undefined) {
            throw new RangeError(`${unread(value)} is not a number a message is given`);
        }
        return number;
    }
    if (typeof value === 'bigint') {
        // A whole number has as many digits at most as a number written as text may have.
        const number = Decimal.number(value.toString());
        if (number === undefined) {
            throw new RangeError(`${value.toString()} is not a number a message is given`);
        }
        return number;
    }
    if (typeof value === 'string') {
        return whole(value);
    }
    if (value instanceof MessageNumber) {
        return value.own();
    }
    if (Array.isArray(value)) {
        return (value as readonly unknown[]).map((text) => {
            if (typeof text !== 'string') {
                throw new TypeError('a list of strings was expected');
            }
            return whole(text);
        });
    }
    throw new TypeError(
        'a value of a message is a number, a bigint, a string, a MessageNumber or a list of strings',
    );
}

/** `options` as a record, by name in order. */
function record(options: ReadonlyMap<string, string> | undefined): Record<string, string> {
    return Object.fromEntries(options ?? []);
}

/**
 * The application's functions. What they throw is kept, and thrown once the message is written:
 * the call is an unsupported operation, and so is every call after it.
 */
export class Bridge {
    /** What the functions threw, where they threw. */
    thrown: { readonly error: unknown } | undefined = undefined;
    readonly #functions: Functions;

    constructor(functions: Functions) {
        this.#functions = functions;
    }

    /** What the function resolved to, the kind of error, or nothing where there is no such function. */
    call(name: string, call: Called): Resolved | FunctionErrorKind | undefined {
        if (this.thrown !== undefined) {
            return 'unsupported_operation';
        }
        try {
            return this.#answer(name, call);
        } catch (error) {
            this.thrown = { error };
            return 'unsupported_operation';
        }
    }

    #answer(name: string, call: Called): Resolved | FunctionErrorKind | undefined {
        const answer: unknown = this.#functions(name, {
            locale: call.locale.toString(),
            operand: call.operand === undefined ? undefined : operand(call.operand),
            options: record(call.options),
            variable: [...call.variable],
        });
        if (answer === null || answer === undefined) {
            return undefined;
        }
        if (typeof answer === 'string') {
            return kind(answer);
        }
        if (typeof answer !== 'object' || Array.isArray(answer)) {
            throw new TypeError('a function answers nothing, an error or what it resolved to');
        }
        return read(answer as Readonly<Record<string, unknown>>);
    }
}

/** `resolved` as a function is given it. */
function operand(resolved: Resolved): Operand {
    const value = resolved.value;
    return {
        value: value instanceof Decimal ? MessageNumber.decimal(value) : value,
        options: record(resolved.options),
        text: resolved.text,
        textError: resolved.textError,
        chooses: resolved.chooses,
        direction: resolved.direction,
        errors: resolved.errors ?? [],
    };
}

/** The kind of error named `name`. */
function kind(name: string): FunctionErrorKind {
    if (!isFunctionKind(name)) {
        throw new RangeError(`${name} is no kind of error a function gives`);
    }
    return name;
}

/** The text `value` is, where it is text. */
function text(value: unknown): string | undefined {
    return typeof value === 'string' ? whole(value) : undefined;
}

function texts(list: readonly unknown[]): string[] {
    return list.map((one) => {
        const read = text(one);
        if (read === undefined) {
            throw new TypeError('a list of strings was expected');
        }
        return read;
    });
}

/**
 * What a function resolved to, from what it answered: `value` and `text` at least, and
 * `textError` in place of `text` where it cannot be written.
 */
function read(answer: Readonly<Record<string, unknown>>): Resolved {
    const value = answer['value'];
    if (value === null || value === undefined) {
        throw new TypeError('a function resolves to a value');
    }
    const options = new Map<string, string>();
    const asked = answer['options'];
    if (typeof asked === 'object' && asked !== null && !Array.isArray(asked)) {
        for (const [option, written] of Object.entries(asked)) {
            const read = text(written);
            if (read === undefined) {
                throw new TypeError('an option is text');
            }
            options.set(whole(option), read);
        }
    }
    const written = text(answer['text']);
    const error = text(answer['textError']);
    let shown: Written;
    if (written !== undefined) {
        shown = { text: written };
    } else if (error === undefined) {
        throw new TypeError('a function resolves to a text or a textError');
    } else {
        shown = { textError: kind(error) };
    }
    const chooses = Array.isArray(answer['chooses']) ? texts(answer['chooses']) : undefined;
    const direction = text(answer['direction']);
    if (direction !== undefined && direction !== 'ltr' && direction !== 'rtl') {
        throw new RangeError(`${direction} is no direction; it is ltr or rtl`);
    }
    const errors = Array.isArray(answer['errors']) ? texts(answer['errors']).map(kind) : [];
    // The value is read last, as every engine reads it, so that each says the same of an answer
    // with two faults.
    return {
        value: given(value),
        ...shown,
        options: new Map([...options].sort(([one], [other]) => byBytes(one, other))),
        chooses,
        direction,
        errors,
    };
}
