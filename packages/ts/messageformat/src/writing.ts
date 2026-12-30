// Writing a message. There is always an answer: what could not be written has its source in the
// place of it, in braces, and what was wrong is in the errors.
import { append, byBytes, byteLength } from '@nightworksio/lunarlight-shared';
import type { Tag } from '@nightworksio/lunarlight-locale';

import { MOST_CALLS } from './bounds.ts';
import { item, nfc } from './chars.ts';
import { Decimal } from './decimal.ts';
import { type ErrorKind, type FunctionErrorKind, MessageError } from './error.ts';
import {
    type Bridge,
    type Called,
    type Chosen,
    type Direction,
    type FormatFunction,
    type Held,
    type MessageFunction,
    type Resolved,
    type Taken,
    textOf,
} from './function.ts';
import { dated } from './dates.ts';
import { listText } from './localize.ts';
import { numeric, plain } from './numeric.ts';
import type { Starts } from './place.ts';
import { isCategory } from './plural.ts';
import type { Annotation, Expression, Markup, Pattern, Setting, Tree, Variant } from './tree.ts';

/** How many bytes of values are written before the rest are left out. A short message can use a long value very often. */
export const MOST_BYTES = 1_048_576;

// The isolates of Unicode's bidirectional algorithm, written as escapes so that a reader sees them.
const LTR = '\u2066';
const RTL = '\u2067';
const FIRST_STRONG = '\u2068';
const POP = '\u2069';

/**
 * A part of a message that was written that is not text: one of `value`, `isolate`, `fallback`,
 * `open`, `close` and `standalone`, and where there are any its `id`, `direction` and `options`.
 */
export interface FormattedPart {
    readonly value?: string;
    readonly isolate?: string;
    readonly fallback?: string;
    readonly open?: string;
    readonly close?: string;
    readonly standalone?: string;
    readonly id?: string;
    readonly direction?: Direction;
    readonly options?: Readonly<Record<string, string>>;
}

/** What an expression is. */
interface Found {
    /** Nothing, when there is no value. */
    value: Resolved | undefined;
    /** Its `u:id`. */
    id: string | undefined;
    /** `ltr` or `rtl`, when it is known which way it is read. */
    direction: Direction | undefined;
    /** Whether the message itself says which way that is. */
    directed: boolean;
    errors: MessageError[];
    /** The declared variables it is made of. */
    from: Set<string>;
}

/**
 * Why a call has no answer: a function's own error, or the formatter's, that there is no function
 * of the name or that the message calls too often.
 */
type Unanswered = FunctionErrorKind | 'unknown_function' | 'too_many_calls';

function found(value?: Resolved, errors: MessageError[] = []): Found {
    return { value, id: undefined, direction: undefined, directed: false, errors, from: new Set() };
}

/** What every message can call: the functions MF2 has here, and the application's own beside them. */
function builtin(
    name: string,
    call: Called,
    others: (name: string, call: Called) => Resolved | Unanswered,
): Resolved | Unanswered {
    switch (name) {
        case 'string':
            return string(call);
        case 'number':
        case 'integer':
        case 'offset':
        case 'percent':
            return numeric(name, call);
        case 'icu:list':
            return list(call);
        case 'date':
        case 'time':
        case 'datetime':
            return dated(name, call);
        default:
            return others(name, call);
    }
}

/** `:icu:list`: a list as the locale writes one of its `style`, `and`, `or` or `unit`. */
function list(call: Called): Resolved | FunctionErrorKind {
    const value = call.operand?.value;
    if (!Array.isArray(value)) {
        return 'bad_operand';
    }
    return { value, text: listText(call.locale, value, textOf(call.options.get('style'))) };
}

function string(call: Called): Resolved | FunctionErrorKind {
    const text = textOf(call.operand);
    return text === undefined ? 'bad_operand' : { value: text, text, chooses: [nfc(text)] };
}

/**
 * The keys the variants have for the selector at `at`, each once, in the order the message has
 * them: those a selector is asked about.
 */
function offered(variants: readonly Variant[], at: number): string[] {
    const keys = new Set<string>();
    for (const variant of variants) {
        const key = variant.keys[at];
        if (key !== undefined) {
            keys.add(key);
        }
    }
    return [...keys];
}

/**
 * What one of the functions every message can use answers of the keys the variants have for the
 * selector at `at`: those it matches, best first, and, by a number, the keys that are neither a
 * number nor a plural category.
 */
function own(
    chooses: readonly string[],
    number: boolean,
    variants: readonly Variant[],
    at: number,
): Chosen {
    const bad = offered(variants, at).filter(
        (key) => number && !Decimal.isNumber(key) && !isCategory(key),
    );
    return { matches: chooses, bad };
}

/** A value and its options, as a function is given one. */
function taken(resolved: Resolved): Taken {
    return { value: resolved.value, options: resolved.options ?? new Map() };
}

/** What is written of an expression that has no value. */
function source(expression: Expression): string {
    const operand = expression.operand;
    if (operand === undefined) {
        return `:${String(expression.function?.name)}`;
    }
    if (operand.variable) {
        return `$${operand.value}`;
    }
    const literal = operand.value.replaceAll('\\', String.raw`\\`).replaceAll('|', String.raw`\|`);
    return `|${literal}|`;
}

export class Writing {
    readonly parts: (string | FormattedPart)[] = [];
    /** All the parts together: a markup is no text, and a value there is none of is its source in braces. */
    text = '';
    errors: MessageError[] = [];
    readonly #declared = new Map<string, Found>();
    /** The declared variables whose errors are in the answer. */
    readonly #told = new Set<string>();
    /** How many bytes the values that were used have together. */
    #used = 0;
    /** How many times the application's functions were called. */
    #calls = 0;
    readonly #rtl: boolean;
    readonly #locale: Tag;
    readonly #arguments: ReadonlyMap<string, Held>;
    readonly #functions: Bridge;
    readonly #isolate: boolean;
    /** Where the lines of the message start, for the place of an error. */
    readonly #starts: Starts;

    private constructor(
        locale: Tag,
        values: ReadonlyMap<string, Held>,
        functions: Bridge,
        isolate: boolean,
        starts: Starts,
    ) {
        this.#locale = locale;
        this.#arguments = values;
        this.#functions = functions;
        this.#isolate = isolate;
        this.#starts = starts;
        this.#rtl = locale.direction() === 'rtl';
    }

    /** The error `kind` about the bytes from `start` to `end`. */
    #mistake(kind: ErrorKind, start: number, end: number): MessageError {
        return new MessageError(kind, this.#starts.place(start), end);
    }

    /**
     * Writes `message` with these values, by their names in NFC. Where `isolate` is not given, the
     * characters that keep a value read in another direction from moving the text around it are
     * written in MF2 and not in MF1.
     */
    static format(
        message: Tree,
        locale: Tag,
        values: ReadonlyMap<string, Held>,
        isolate: boolean | undefined,
        functions: Bridge,
    ): Writing {
        const writing = new Writing(
            locale,
            values,
            functions,
            isolate ?? message.mf2,
            message.starts,
        );
        for (const declaration of message.declarations) {
            writing.#declared.set(declaration.name, writing.#resolve(declaration.value));
        }
        writing.#pattern(message.pattern);
        return writing;
    }

    #pattern(pattern: Pattern): void {
        for (const part of pattern) {
            if (part.type === 'text') {
                this.parts.push(part.text);
                this.text += part.text;
            } else if (part.type === 'expression') {
                this.#expression(part);
            } else if (part.type === 'markup') {
                this.#markup(part);
            } else {
                const chosen = this.#selectors(part.selectors, part.variants);
                this.#pattern(this.#choose(chosen, part.variants));
            }
        }
    }

    #expression(expression: Expression): void {
        const resolved = this.#resolve(expression);
        const value = resolved.value;
        if (value !== undefined && value.textError === undefined) {
            const part: FormattedPart = {
                ...(resolved.direction === undefined ? {} : { direction: resolved.direction }),
                ...(resolved.id === undefined ? {} : { id: resolved.id }),
                value: value.text,
            };
            this.#isolated(part, value.text, this.#mark(resolved.direction, resolved.directed));
        } else {
            if (value?.textError !== undefined) {
                this.#error(value.textError, expression);
            }
            const written = source(expression);
            this.#isolated({ fallback: written }, `{${written}}`, FIRST_STRONG);
        }
        this.#tell(resolved);
    }

    /**
     * The mark that isolates a part read in `direction`, where it needs one: one that is read from
     * left to right needs none in a message that is too, unless it says which way it is read.
     */
    #mark(direction: Direction | undefined, directed: boolean): string | undefined {
        if (direction === 'ltr') {
            return this.#rtl || directed ? LTR : undefined;
        }
        return direction === 'rtl' ? RTL : FIRST_STRONG;
    }

    /** Adds a part that may be read in another direction than the message, written as `text`, isolated by `mark`. */
    #isolated(part: FormattedPart, text: string, mark: string | undefined): void {
        if (!this.#isolate || mark === undefined) {
            this.parts.push(part);
            this.text += text;
            return;
        }
        this.parts.push({ isolate: mark }, part, { isolate: POP });
        this.text += mark + text + POP;
    }

    #markup(markup: Markup): void {
        const marked = found();
        const known = new Map<string, string>();
        for (const option of markup.options) {
            const text = textOf(this.#option(option, marked));
            if (text === undefined) {
                marked.errors.push(this.#mistake('bad_option', option.start, option.end));
            } else {
                known.set(option.name, text);
            }
        }
        const options = new Map([...known].sort(([one], [other]) => byBytes(one, other)));
        if (options.has('u:dir')) {
            options.delete('u:dir');
            this.errors.push(this.#mistake('bad_option', markup.start, markup.end));
        }
        const id = options.get('u:id');
        options.delete('u:id');
        this.parts.push({
            [markup.kind]: markup.name,
            ...(id === undefined ? {} : { id }),
            ...(options.size === 0 ? {} : { options: Object.fromEntries(options) }),
        });
        this.#tell(marked);
    }

    /**
     * What each selector answers of the keys its variants have for it: the keys it matches, best
     * first, and those it finds bad. A selector nothing can be chosen by answers nothing, and
     * matches no key.
     */
    #selectors(
        selectors: readonly Expression[],
        variants: readonly Variant[],
    ): (Chosen | undefined)[] {
        return selectors.map((selector, at) => {
            const resolved = this.#resolve(selector);
            const value = resolved.value;
            this.#tell(resolved);
            let answer: Chosen | Unanswered = 'bad_selector';
            if (value?.chooses !== undefined) {
                answer = own(value.chooses, value.value instanceof Decimal, variants, at);
            } else if (value?.by !== undefined) {
                answer = this.#selected(value.by, taken(value), offered(variants, at));
            }
            if (typeof answer === 'string') {
                this.#error(answer, selector);
                return undefined;
            }
            return answer;
        });
    }

    /**
     * The pattern of the best variant: the one whose first key is the best, then its second. A
     * message that was read has a variant for every value.
     */
    #choose(keys: readonly (Chosen | undefined)[], variants: readonly Variant[]): Pattern {
        let best: Pattern = [];
        let bestRanks: number[] | undefined;
        for (const variant of variants) {
            const ranks = this.#ranks(keys, variant);
            if (ranks.includes(undefined)) {
                continue;
            }
            const ranked = ranks as number[];
            if (bestRanks === undefined || below(ranked, bestRanks)) {
                best = variant.pattern;
                bestRanks = ranked;
            }
        }
        return best;
    }

    /**
     * Where each key of `variant` stands among those its selector chooses, best first: nothing for
     * one that is not chosen, and a key that matches anything after every one that is chosen.
     */
    #ranks(chosen: readonly (Chosen | undefined)[], variant: Variant): (number | undefined)[] {
        const ranks: (number | undefined)[] = [];
        // A message that was read has as many keys in each variant as it has selectors.
        for (const [at, answer] of chosen.entries()) {
            const key = variant.keys[at];
            if (key === undefined) {
                ranks.push(Number.MAX_SAFE_INTEGER);
                continue;
            }
            if (answer?.bad?.includes(key) === true) {
                this.errors.push(this.#mistake('bad_variant_key', variant.start, variant.end));
            }
            const rank = answer?.matches.indexOf(key) ?? -1;
            ranks.push(rank < 0 ? undefined : rank);
        }
        return ranks;
    }

    #resolve(expression: Expression): Found {
        const operand = expression.operand;
        let resolved: Found;
        if (operand === undefined) {
            resolved = found();
        } else if (operand.variable) {
            resolved = this.#variable(operand.value, expression.start, expression.end);
        } else {
            resolved = found({ value: operand.value, text: operand.value });
        }
        if (
            expression.function !== undefined &&
            (operand === undefined || resolved.value !== undefined)
        ) {
            this.#call(expression.function, expression, resolved);
        }
        return resolved;
    }

    #variable(name: string, start: number, end: number): Found {
        if (this.#used > MOST_BYTES) {
            return found(undefined, [this.#mistake('too_long', start, end)]);
        }
        const declared = this.#declared.get(name);
        const given = this.#arguments.get(name);
        let resolved: Found;
        if (declared !== undefined) {
            resolved = { ...declared, errors: [], from: new Set([name]) };
        } else if (given !== undefined) {
            const value = this.#given(given);
            resolved = { ...found(value), direction: value.direction };
        } else {
            return found(undefined, [this.#mistake('unresolved_variable', start, end)]);
        }
        if (resolved.value !== undefined && resolved.value.textError === undefined) {
            this.#used += byteLength(resolved.value.text);
        }
        return resolved;
    }

    /**
     * The application's function of this name, to be called once: a name it has no function of is
     * unknown, and no call, and each call past {@link MOST_CALLS} is too many, which is the
     * formatter's to say and no function's. A call that may be made is counted.
     */
    #counted(name: string): MessageFunction | FormatFunction | Unanswered {
        const function_ = this.#functions.get(name);
        if (function_ === undefined) {
            return 'unknown_function';
        }
        if (this.#calls >= MOST_CALLS) {
            return 'too_many_calls';
        }
        this.#calls += 1;
        return function_;
    }

    /** What the application's function of this name makes of `call`, the call counted. */
    readonly #others = (name: string, call: Called): Resolved | Unanswered => {
        const function_ = this.#counted(name);
        return typeof function_ === 'string'
            ? function_
            : this.#functions.format(name, function_, call);
    };

    /** What the application's function of this name answers of `keys` by `value`, the call counted. */
    #selected(name: string, value: Taken, keys: readonly string[]): Chosen | Unanswered {
        const function_ = this.#counted(name);
        return typeof function_ === 'string'
            ? function_
            : this.#functions.select(function_, value, keys, this.#locale);
    }

    /** A value the message was given, as it is when no function says how. */
    #given(value: Held): Resolved {
        if (typeof value === 'string') {
            return { value, text: value };
        }
        if (value instanceof Decimal) {
            return plain(value, this.#locale);
        }
        return { value, text: listText(this.#locale, value) };
    }

    /** Makes of `resolved` what a function makes of it. */
    #call(called: Annotation, expression: Expression, resolved: Found): void {
        const [options, variable] = this.#options(called.options, resolved);
        const errors: ErrorKind[] = [];
        // What the message says of a value itself is text, and a value that is none is a bad option.
        const said = (name: string): string | undefined => {
            const option = options.get(name);
            options.delete(name);
            const text = textOf(option);
            if (option !== undefined && text === undefined) {
                errors.push('bad_option');
            }
            return text;
        };
        const id = said('u:id');
        const asked = said('u:dir');
        const operand = resolved.value === undefined ? undefined : taken(resolved.value);
        const answer = builtin(
            called.name,
            { locale: this.#locale, operand, options, variable },
            this.#others,
        );
        resolved.id = id;
        if (typeof answer === 'string') {
            errors.push(answer);
            resolved.value = undefined;
        } else {
            append(errors, answer.errors ?? []);
            resolved.direction = answer.direction;
            resolved.value = answer;
        }
        resolved.directed = true;
        if (asked === 'ltr' || asked === 'rtl') {
            resolved.direction = asked;
        } else if (asked === 'auto') {
            resolved.direction = undefined;
        } else {
            resolved.directed = false;
            if (asked !== undefined && asked !== 'inherit') {
                errors.push('bad_option');
            }
        }
        for (const kind of errors) {
            resolved.errors.push(this.#mistake(kind, expression.start, expression.end));
        }
    }

    /**
     * The options that have a value, each as a function is given an operand, in the order of their
     * names, and the names of those that have it from a variable, in order. An option of a variable
     * that has no value is a bad option, which is added to `resolved` with what is wrong with the
     * variable.
     */
    #options(options: readonly Setting[], resolved: Found): [Map<string, Taken>, string[]] {
        const known = new Map<string, Taken>();
        const variable = new Set<string>();
        for (const option of options) {
            if (option.value.variable) {
                variable.add(option.name);
            }
            const value = this.#option(option, resolved);
            if (value === undefined) {
                resolved.errors.push(this.#mistake('bad_option', option.start, option.end));
            } else {
                known.set(option.name, value);
            }
        }
        return [
            new Map([...known].sort(([one], [other]) => byBytes(one, other))),
            [...variable].sort(byBytes),
        ];
    }

    /**
     * The value of an option, as a function is given an operand, or nothing where it is a variable
     * that has none. What is wrong with the variable is added to `resolved`.
     */
    #option(option: Setting, resolved: Found): Taken | undefined {
        const value = option.value;
        if (!value.variable) {
            return { value: value.value, options: new Map() };
        }
        const other = this.#variable(value.value, option.start, option.end);
        append(resolved.errors, other.errors);
        for (const name of other.from) {
            resolved.from.add(name);
        }
        return other.value === undefined ? undefined : taken(other.value);
    }

    /**
     * Adds what was wrong with something that is used, and with the declared variables it is made
     * of. One that nothing uses may be as wrong as it likes.
     */
    #tell(resolved: Found): void {
        append(this.errors, resolved.errors);
        const from = [...resolved.from];
        for (let name = from.pop(); name !== undefined; name = from.pop()) {
            const declared = this.#declared.get(name);
            if (declared !== undefined && !this.#told.has(name)) {
                this.#told.add(name);
                append(this.errors, declared.errors);
                append(from, declared.from);
            }
        }
    }

    #error(kind: ErrorKind, expression: Expression): void {
        this.errors.push(this.#mistake(kind, expression.start, expression.end));
    }
}

/**
 * Whether the ranks of one variant are better than another's: by the first, then the second. The
 * variants of a message that was read have as many keys each.
 */
function below(ranks: readonly number[], others: readonly number[]): boolean {
    // The first rank that differs decides. No two variants have the same ranks, for then they
    // would have the same keys.
    const at = ranks.findIndex((rank, at) => rank !== item(others, at, 0));
    const rank = item(ranks, at, 0);
    return Math.min(rank, item(others, at, 0)) === rank;
}
