// Writing a message. There is always an answer: what could not be written has its source in the
// place of it, in braces, and what was wrong is in the errors.
import { byBytes, byteLength } from '@nightworksio/lunarlight-bytes';
import type { Tag } from '@nightworksio/lunarlight-locale';

import { item, nfc } from './chars.ts';
import { Decimal } from './decimal.ts';
import { type ErrorKind, MessageError } from './error.ts';
import {
    type Bridge,
    type Called,
    type Direction,
    type FunctionErrorKind,
    type Held,
    type Resolved,
    listed,
} from './function.ts';
import { numeric, plain } from './numeric.ts';
import { isCategory } from './plural.ts';
import type { Annotation, Expression, Markup, Pattern, Setting, Tree, Variant } from './tree.ts';

/** How many bytes of values are written before the rest are left out. A short message can use a long value very often. */
export const MOST_BYTES = 1_048_576;

/**
 * How many times one message calls the application's functions: a call past it is not made, and
 * is an error of its own. No message a translator writes calls them as often, and a host asked
 * each call across a boundary that cannot call back writes the message once for each one.
 */
export const MOST_CALLS = 64;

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

/** The keys a selector chooses, best first, where it chooses any, and whether they are those of a number. */
type Chosen = readonly [readonly string[] | undefined, boolean];

/** Why a call has no answer: a function's own error, or the bound on calls, the formatter's. */
type Unanswered = FunctionErrorKind | 'too_many_calls';

function found(value?: Resolved, errors: MessageError[] = []): Found {
    return { value, id: undefined, direction: undefined, directed: false, errors, from: new Set() };
}

/** What every message can call: the functions MF2 has here, and the application's own beside them. */
function builtin(
    name: string,
    call: Called,
    others: (name: string, call: Called) => Resolved | Unanswered | undefined,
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
        // How a locale writes a date is data that is not here.
        case 'date':
        case 'time':
        case 'datetime':
            return 'unsupported_operation';
        default:
            return others(name, call) ?? 'unknown_function';
    }
}

function list(call: Called): Resolved | FunctionErrorKind {
    const value = call.operand?.value;
    return Array.isArray(value) ? { value, text: listed(value) } : 'bad_operand';
}

function string(call: Called): Resolved | FunctionErrorKind {
    const value = call.operand?.value;
    if (value === undefined || Array.isArray(value)) {
        return 'bad_operand';
    }
    const text = value.toString();
    return { value: text, text, chooses: [nfc(text)] };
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
    readonly #functions: Bridge | undefined;
    readonly #isolate: boolean;

    private constructor(
        locale: Tag,
        values: ReadonlyMap<string, Held>,
        functions: Bridge | undefined,
        isolate: boolean,
    ) {
        this.#locale = locale;
        this.#arguments = values;
        this.#functions = functions;
        this.#isolate = isolate;
        this.#rtl = locale.direction() === 'rtl';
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
        functions: Bridge | undefined,
    ): Writing {
        const writing = new Writing(locale, values, functions, isolate ?? message.mf2);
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
                this.#pattern(this.#choose(this.#selectors(part.selectors), part.variants));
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
        const [options] = this.#options(markup.options, marked);
        if (options.has('u:dir')) {
            options.delete('u:dir');
            this.errors.push(new MessageError('bad_option', markup.start, markup.end));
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
     * The keys each selector chooses, best first, or none where nothing can be chosen by it, and
     * whether they are those of a number.
     */
    #selectors(selectors: readonly Expression[]): Chosen[] {
        return selectors.map((selector) => {
            const resolved = this.#resolve(selector);
            const value = resolved.value;
            const chooses = value?.chooses;
            this.#tell(resolved);
            if (chooses === undefined) {
                this.#error('bad_selector', selector);
            }
            return [chooses, value?.value instanceof Decimal];
        });
    }

    /**
     * The pattern of the best variant: the one whose first key is the best, then its second. A
     * message that was read has a variant for every value.
     */
    #choose(keys: readonly Chosen[], variants: readonly Variant[]): Pattern {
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
    #ranks(keys: readonly Chosen[], variant: Variant): (number | undefined)[] {
        const ranks: (number | undefined)[] = [];
        // A message that was read has as many keys in each variant as it has selectors.
        for (const [at, [chooses, number]] of keys.entries()) {
            const key = variant.keys[at];
            if (key === undefined) {
                ranks.push(Number.MAX_SAFE_INTEGER);
                continue;
            }
            if (number && !Decimal.isNumber(key) && !isCategory(key)) {
                this.errors.push(new MessageError('bad_variant_key', variant.start, variant.end));
            }
            const rank = chooses?.indexOf(key) ?? -1;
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
            return found(undefined, [new MessageError('too_long', start, end)]);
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
            return found(undefined, [new MessageError('unresolved_variable', start, end)]);
        }
        if (resolved.value !== undefined && resolved.value.textError === undefined) {
            this.#used += byteLength(resolved.value.text);
        }
        return resolved;
    }

    /**
     * The application's functions, each call of them counted, whether or not there is one of the
     * name, and none made once {@link MOST_CALLS} were.
     */
    readonly #others = (name: string, call: Called): Resolved | Unanswered | undefined => {
        if (this.#calls >= MOST_CALLS) {
            return 'too_many_calls';
        }
        this.#calls += 1;
        return this.#functions?.call(name, call);
    };

    /** A value the message was given, as it is when no function says how. */
    #given(value: Held): Resolved {
        if (typeof value === 'string') {
            return { value, text: value };
        }
        if (value instanceof Decimal) {
            return plain(value, this.#locale);
        }
        return { value, text: listed(value) };
    }

    /** Makes of `resolved` what a function makes of it. */
    #call(called: Annotation, expression: Expression, resolved: Found): void {
        const [options, variable] = this.#options(called.options, resolved);
        const id = options.get('u:id');
        const asked = options.get('u:dir');
        options.delete('u:id');
        options.delete('u:dir');
        const answer = builtin(
            called.name,
            { locale: this.#locale, operand: resolved.value, options, variable },
            this.#others,
        );
        const errors: ErrorKind[] = [];
        resolved.id = id;
        if (typeof answer === 'string') {
            errors.push(answer);
            resolved.value = undefined;
        } else {
            errors.push(...(answer.errors ?? []));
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
            resolved.errors.push(new MessageError(kind, expression.start, expression.end));
        }
    }

    /**
     * The options that have a value, in the order of their names, and the names of those that
     * have it from a variable, in order. What is wrong with the others is added to `resolved`.
     */
    #options(options: readonly Setting[], resolved: Found): [Map<string, string>, string[]] {
        const known = new Map<string, string>();
        const variable = new Set<string>();
        for (const option of options) {
            const value = option.value;
            let text: string | undefined = value.value;
            if (value.variable) {
                variable.add(option.name);
                const other = this.#variable(value.value, option.start, option.end);
                resolved.errors.push(...other.errors);
                for (const name of other.from) {
                    resolved.from.add(name);
                }
                const given = other.value?.value;
                text = given === undefined || Array.isArray(given) ? undefined : given.toString();
            }
            if (text === undefined) {
                resolved.errors.push(new MessageError('bad_option', option.start, option.end));
            } else {
                known.set(option.name, text);
            }
        }
        return [
            new Map([...known].sort(([one], [other]) => byBytes(one, other))),
            [...variable].sort(byBytes),
        ];
    }

    /**
     * Adds what was wrong with something that is used, and with the declared variables it is made
     * of. One that nothing uses may be as wrong as it likes.
     */
    #tell(resolved: Found): void {
        this.errors.push(...resolved.errors);
        const from = [...resolved.from];
        for (let name = from.pop(); name !== undefined; name = from.pop()) {
            const declared = this.#declared.get(name);
            if (declared !== undefined && !this.#told.has(name)) {
                this.#told.add(name);
                this.errors.push(...declared.errors);
                from.push(...declared.from);
            }
        }
    }

    #error(kind: ErrorKind, expression: Expression): void {
        this.errors.push(new MessageError(kind, expression.start, expression.end));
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
