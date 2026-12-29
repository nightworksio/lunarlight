// The values a message is given, and the application's own functions.
import { byBytes, wellFormed } from '@nightworksio/lunarlight-bytes';
import type { Direction, Tag } from '@nightworksio/lunarlight-locale';

import { nfc } from './chars.ts';
import { Decimal } from './decimal.ts';
import { FunctionError, type FunctionErrorKind, isFunctionKind } from './error.ts';
import { MessageNumber } from './number.ts';

/**
 * A value a message is given: a `number`, a `bigint` or a {@link MessageNumber} is a number, a
 * string is text, and a list of strings is a list.
 */
export type Value = number | bigint | string | MessageNumber | readonly string[];

/** Which way a text is read: the locale package's, which says it of a language as well. */
export type { Direction };

/**
 * A value as a function is given it: the value, and the options the function that resolved it
 * gives the next with it, each a value as a function is given one.
 */
export interface Input {
    /** Text, a number or a list. */
    readonly value: string | MessageNumber | readonly string[];
    /** Its options, by name in order. */
    readonly options: Readonly<Record<string, Input>>;
}

/** What a function of the application's is called with. */
export interface Call {
    /** The locale the message is written for. */
    readonly locale: string;
    /** What the function before it resolved to, where there is a value. */
    readonly operand: Input | undefined;
    /** Its options that have a value, each resolved as an operand is, by name in order. */
    readonly options: Readonly<Record<string, Input>>;
    /** The names of the options whose value is a variable's, in order. */
    readonly variable: readonly string[];
}

/** An option of what a function resolved to: a value, and its own options where it has any. */
export interface AnswerOption {
    readonly value: Value;
    readonly options?: Readonly<Record<string, AnswerOption>>;
}

/**
 * What a function of the application's resolved to: its value, the options another function is
 * given with it, and how it is written, or the error that stops it being written, as for a value
 * that only selects. A value that `selects` is asked of with the keys of the variants. A
 * `direction` that is null is none; any other field that is null, or that is not named here, is
 * refused.
 */
export interface Answer {
    readonly value: Value;
    readonly text: string | { readonly error: FunctionErrorKind };
    readonly options?: Readonly<Record<string, AnswerOption>>;
    readonly direction?: Direction | null;
    readonly selects?: boolean;
    readonly errors?: readonly FunctionErrorKind[];
}

/**
 * What a function answers of the keys of the variants: those it matches, best first, and those it
 * finds bad, each a `bad_variant_key` at every variant that has it.
 */
export interface Selection {
    readonly matches: readonly string[];
    readonly bad?: readonly string[];
}

/**
 * One of the application's functions that selects. It is asked to `format` each value it is
 * called with, and to `select` by a value it resolved and said it selects by, with the keys the
 * variants have for it, each once, in the order the message has them, and the locale the message
 * is written for, by whose rules a key such as a plural category is matched. Either throws a
 * {@link FunctionError} where it fails.
 */
export interface MessageFunction {
    format(call: Call): string | Answer;
    select(value: Input, keys: readonly string[], locale: string): Selection;
}

/** One of the application's functions that never selects: what it resolves a call to. */
export type FormatFunction = (call: Call) => string | Answer;

/**
 * The application's own functions, by their names, each a {@link MessageFunction} or a
 * {@link FormatFunction}. A name should have a namespace, as in `shop:price`. A function answers
 * text alone for a value that is that text and selects nothing.
 */
export type Functions = Readonly<Record<string, MessageFunction | FormatFunction>>;

/** A value as a message holds it once it is given: text, a number, or a list. */
export type Held = string | Decimal | readonly string[];

/** A value and its options, as the engine gives a function one. */
export interface Taken {
    readonly value: Held;
    /** Its options, in the order of their names. */
    readonly options: ReadonlyMap<string, Taken>;
}

/**
 * How a value is written, or in its place the error that stops it being written, as for a value
 * that only selects.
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
    readonly options?: ReadonlyMap<string, Taken>;
    /**
     * The keys of the variants one of the functions every message can use matches by it, best
     * first, and none for a value nothing can be chosen by.
     */
    readonly chooses?: readonly string[] | undefined;
    /** The application's function that is asked to select by it, where it selects. */
    readonly by?: string | undefined;
    /** `ltr` or `rtl`, when it is known which way the text is read. */
    readonly direction?: Direction | undefined;
    /** What is wrong, though there is an answer. */
    readonly errors?: readonly FunctionErrorKind[];
}

/** What a function is given, within the engine. */
export interface Called {
    readonly locale: Tag;
    readonly operand: Taken | undefined;
    /** Its options, in the order of their names. */
    readonly options: ReadonlyMap<string, Taken>;
    /** The names of the options that have the value of a variable, in order. */
    readonly variable: readonly string[];
}

/** What a selector answers within the engine: the keys it matches, best first, and those it finds bad. */
export interface Chosen {
    readonly matches: readonly string[];
    /** Nothing where the selector named none. */
    readonly bad: readonly string[] | undefined;
}

/** A list, as it is written where nothing says how: with commas, as no locale's data is here. */
export function listed(items: readonly string[]): string {
    return items.join(', ');
}

/** The text of a value that can be read as one: text itself, or a number as MF2 writes it. */
export function textOf(taken: Taken | undefined): string | undefined {
    const value = taken?.value;
    return value === undefined || Array.isArray(value) ? undefined : value.toString();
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
        return wellFormed(value);
    }
    if (value instanceof MessageNumber) {
        return value.own();
    }
    if (Array.isArray(value)) {
        return (value as readonly unknown[]).map((text) => {
            if (typeof text !== 'string') {
                throw new TypeError('a list of strings was expected');
            }
            return wellFormed(text);
        });
    }
    throw new TypeError(
        'a value of a message is a number, a bigint, a string, a MessageNumber or a list of strings',
    );
}

/** `taken` as a function is given it. */
function input(taken: Taken): Input {
    const value = taken.value;
    return {
        value: value instanceof Decimal ? MessageNumber.decimal(value) : value,
        options: inputs(taken.options),
    };
}

/** `options` as a function is given them, by name in order. */
function inputs(options: ReadonlyMap<string, Taken>): Record<string, Input> {
    return Object.fromEntries([...options].map(([name, option]) => [name, input(option)]));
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
    return typeof value === 'string' ? wellFormed(value) : undefined;
}

/** Whether `value` is an object of fields, and no list. */
function fields(value: unknown): value is Readonly<Record<string, unknown>> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** The fields of what a function resolved to, of an option of it, and of a selection. */
const RESOLVED = new Set(['value', 'text', 'options', 'direction', 'selects', 'errors']);
const OPTION = new Set(['value', 'options']);
const SELECTION = new Set(['matches', 'bad']);

/**
 * Refuses a field of `answer` that is none of `known`, as the bridge refuses one, so that a field
 * written wrong is not taken for one left out.
 */
function only(
    answer: Readonly<Record<string, unknown>>,
    known: ReadonlySet<string>,
    of: string,
): void {
    const other = Object.keys(answer).find((name) => !known.has(name));
    if (other !== undefined) {
        throw new TypeError(`${other} is no field of ${of}`);
    }
}

function texts(list: unknown): string[] {
    if (!Array.isArray(list)) {
        throw new TypeError('a list of strings was expected');
    }
    return (list as readonly unknown[]).map((one) => {
        const read = text(one);
        if (read === undefined) {
            throw new TypeError('a list of strings was expected');
        }
        return read;
    });
}

/** Options a function answered, each a value and its own options, in the order of their names. */
function options(answered: unknown): Map<string, Taken> {
    const read = new Map<string, Taken>();
    if (answered === undefined) {
        return read;
    }
    if (!fields(answered)) {
        throw new TypeError('the options are an object of values');
    }
    for (const [name, option] of Object.entries(answered)) {
        if (!fields(option)) {
            throw new TypeError('an option is a value and its options');
        }
        only(option, OPTION, 'an option');
        if (option['value'] === undefined || option['value'] === null) {
            throw new TypeError('an option is a value and its options');
        }
        // The value is read last, as every implementation reads it, so that each refuses the same
        // fault of an option with two.
        const own = options(option['options']);
        read.set(wellFormed(name), { value: given(option['value']), options: own });
    }
    return new Map([...read].sort(([one], [other]) => byBytes(one, other)));
}

/** How a value a function resolved is written, or the error that stops it. */
function written(answered: unknown): Written {
    const shown = text(answered);
    if (shown !== undefined) {
        return { text: shown };
    }
    const error = fields(answered) ? text(answered['error']) : undefined;
    if (!fields(answered) || error === undefined || Object.keys(answered).length !== 1) {
        throw new TypeError('a function resolves to a text or the error that stops it');
    }
    return { textError: kind(error) };
}

/**
 * What a function resolved to, from what it answered: text alone, or a value with its text or the
 * error that stops it being written. A value that selects is asked of by the function of `name`.
 */
function read(answer: unknown, name: string): Resolved {
    const alone = text(answer);
    if (alone !== undefined) {
        return { value: alone, text: alone };
    }
    if (!fields(answer)) {
        throw new TypeError('a function answers text or what it resolved to');
    }
    only(answer, RESOLVED, 'what a function resolved to');
    const value = answer['value'];
    if (value === null || value === undefined) {
        throw new TypeError('a function resolves to a value');
    }
    const own = options(answer['options']);
    const shown = written(answer['text']);
    const direction = towards(answer['direction']);
    const selects = answer['selects'];
    if (selects !== undefined && typeof selects !== 'boolean') {
        throw new TypeError('whether a value selects is true or false');
    }
    const errors = answer['errors'] === undefined ? [] : texts(answer['errors']).map(kind);
    // The value is read last, as every implementation reads it, so that each refuses the same
    // fault of an answer with two.
    return {
        value: given(value),
        ...shown,
        options: own,
        by: selects === true ? name : undefined,
        direction,
        errors,
    };
}

/** The direction a function answered: `ltr`, `rtl`, or none where it is left out or null. */
function towards(answered: unknown): Direction | undefined {
    if (answered === undefined || answered === null) {
        return undefined;
    }
    const direction = text(answered);
    if (direction === undefined) {
        throw new TypeError('a direction is ltr or rtl');
    }
    if (direction !== 'ltr' && direction !== 'rtl') {
        throw new RangeError(`${direction} is no direction; it is ltr or rtl`);
    }
    return direction;
}

/** What a function answered of the keys of the variants. */
function selection(answer: unknown): Chosen {
    if (!fields(answer)) {
        throw new TypeError('a function selects with the keys it matches and those it finds bad');
    }
    only(answer, SELECTION, 'a selection');
    if (!Array.isArray(answer['matches'])) {
        throw new TypeError('a function selects with the keys it matches and those it finds bad');
    }
    const bad = answer['bad'] === undefined ? undefined : texts(answer['bad']);
    return { matches: texts(answer['matches']), bad };
}

/**
 * The application's functions, by their names in NFC.
 *
 * @throws TypeError where one is neither a function nor an object with `format` and `select`
 */
export function named(functions: Functions): ReadonlyMap<string, MessageFunction | FormatFunction> {
    const table = new Map<string, MessageFunction | FormatFunction>();
    for (const [name, function_] of Object.entries(functions)) {
        const given: unknown = function_;
        const selects =
            fields(given) &&
            typeof given['format'] === 'function' &&
            typeof given['select'] === 'function';
        if (typeof given !== 'function' && !selects) {
            throw new TypeError('a function is a function, or an object with format and select');
        }
        table.set(nfc(wellFormed(name)), function_);
    }
    return table;
}

/**
 * The application's functions. What they throw but a {@link FunctionError} is kept, and thrown once
 * the message is written: the call is an unsupported operation, and so is every call after it.
 */
export class Bridge {
    /** What the functions threw, where they threw. */
    thrown: { readonly error: unknown } | undefined = undefined;
    readonly #functions: ReadonlyMap<string, MessageFunction | FormatFunction>;

    constructor(functions: ReadonlyMap<string, MessageFunction | FormatFunction>) {
        this.#functions = functions;
    }

    /** The function of this name, where there is one. */
    get(name: string): MessageFunction | FormatFunction | undefined {
        return this.#functions.get(name);
    }

    /** What `function_`, of this name, resolved to, or the kind of error. */
    format(
        name: string,
        function_: MessageFunction | FormatFunction,
        call: Called,
    ): Resolved | FunctionErrorKind {
        return this.#asked(() => {
            const asked: Call = {
                locale: call.locale.toString(),
                operand: call.operand === undefined ? undefined : input(call.operand),
                options: inputs(call.options),
                variable: [...call.variable],
            };
            const answer: unknown =
                typeof function_ === 'function' ? function_(asked) : function_.format(asked);
            return read(answer, name);
        });
    }

    /** What `function_` answered of `keys` by `value` in `locale`, or the kind of error. */
    select(
        function_: MessageFunction | FormatFunction,
        value: Taken,
        keys: readonly string[],
        locale: Tag,
    ): Chosen | FunctionErrorKind {
        return this.#asked(() => {
            if (typeof function_ !== 'object') {
                throw new TypeError('a function that selects is an object with format and select');
            }
            return selection(function_.select(input(value), [...keys], locale.toString()));
        });
    }

    /** What `ask` answers, the kind of a {@link FunctionError} it throws, or what it throws kept. */
    #asked<T>(ask: () => T): T | FunctionErrorKind {
        if (this.thrown !== undefined) {
            return 'unsupported_operation';
        }
        try {
            return ask();
        } catch (error) {
            if (error instanceof FunctionError) {
                return error.kind;
            }
            this.thrown = { error };
            return 'unsupported_operation';
        }
    }
}
