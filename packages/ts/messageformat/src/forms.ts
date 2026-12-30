// The `Plural-Forms` of a PO file: how many forms a message has, and the C expression that says
// which of them goes with the count `n`, read as GNU gettext reads it and evaluated as gettext
// evaluates it.
//
// The grammar is that of gettext's `plural.y`. Every operator is C's, with C's precedence, from the
// loosest: `?:`, which groups from the right, then `||`, `&&`, `==` `!=`, `<` `>` `<=` `>=`, `+` `-`
// and `*` `/` `%`, which group from the left, and `!`, which binds tightest. There is no unary minus
// and no bitwise operator. Space and tab may stand between any two tokens. A number is decimal even
// with a zero before it, because gettext reads its digits itself rather than as C would, as octal.
//
// A count and a value are 64-bit unsigned numbers, as C's `unsigned long` is where it has 64 bits:
// `+`, `-` and `*` wrap around.
import type { Tag } from '@nightworksio/lunarlight-locale';
import { lineAt, lossy, lower, MOST_U64 } from '@nightworksio/lunarlight-shared';
import { Place } from '@nightworksio/lunarlight-lines';

import { EVALUATED_DEPTH, MOST_FORMS, MOST_FORMS_BYTES, MOST_NODES, MOST_OPEN } from './bounds.ts';
import { isDigit, item, width } from './chars.ts';
import { Decimal } from './decimal.ts';
import {
    type EvaluationKind,
    type FormsErrorKind,
    type PluralFormsExpected,
    Unreadable,
} from './error.ts';
import { CATEGORIES, type Category, Plural } from './plural.ts';

/** The counts the forms are matched by: each from 0 to this, which is what `msgfmt` checks a header with. */
const COUNTED = 1000;

/** How tightly a choice binds: the loosest of all. */
const CHOICE = 0;
/** How tightly `!` binds, tighter than every operator between two operands. */
const NOT = 7;
/** How tightly `n` and a number bind: nothing comes apart from them. */
const LEAF = 8;

/**
 * The operators between two operands, as they are written, each with how tightly it binds, from 1
 * for `||` to 6 for `*`. One that begins another, such as `<` of `<=`, comes after it, so that the
 * longer one is found first.
 */
const OPERATORS: readonly (readonly [string, number])[] = [
    ['||', 1],
    ['&&', 2],
    ['==', 3],
    ['!=', 3],
    ['<=', 4],
    ['>=', 4],
    ['<', 4],
    ['>', 4],
    ['+', 5],
    ['-', 5],
    ['*', 6],
    ['/', 6],
    ['%', 6],
];

const SPACE = 0x20;
const TAB = 0x09;

/** The value for a count, or why there is none. */
type Evaluated = bigint | EvaluationKind;

/** A finding of where a header and CLDR disagree. */
export type FormFinding =
    | { readonly kind: 'unevaluable'; readonly count: string; readonly error: EvaluationKind }
    | { readonly kind: 'out_of_range'; readonly count: string; readonly value: string }
    | { readonly kind: 'unused_form'; readonly form: number }
    | { readonly kind: 'shared_form'; readonly form: number; readonly categories: Category[] }
    | { readonly kind: 'split_category'; readonly category: Category; readonly forms: number[] };

/** How the forms of a header go with the cardinal categories CLDR gives a locale. */
export interface FormMapping {
    /** The categories of each form. */
    readonly forms: Category[][];
    /** The category that names each form, or nothing. */
    readonly names: (Category | null)[];
    /** Where the header and CLDR disagree. */
    readonly findings: FormFinding[];
    /** Whether they agree. */
    readonly agrees: boolean;
}

/** An expression of the count `n`: `n`, a number, `!a`, `a op b` or `a ? b : c`. */
class Node {
    readonly kind: string;
    readonly number: bigint;
    readonly operands: readonly Node[];
    /** How tightly it binds, which says where it needs parentheses. */
    readonly level: number;

    constructor(kind: string, level: number, number = 0n, operands: readonly Node[] = []) {
        this.kind = kind;
        this.level = level;
        this.number = number;
        this.operands = operands;
    }

    /**
     * Its value for the count `n`, `depth` nodes deep at most.
     *
     * The order is gettext's: the left operand first, the right one only where `||` and `&&` need
     * it, and only the branch of a choice that is taken. So `n == 0 || 1 / n` divides by nothing,
     * and a node deeper than `depth` fails only where it is reached.
     */
    value(n: bigint, depth: number): Evaluated {
        if (depth === 0) {
            return 'too_deep';
        }
        const deeper = depth - 1;
        if (this.kind === 'n') {
            return n;
        }
        if (this.kind === 'number') {
            return this.number;
        }
        const [left, middle, right] = this.operands as [Node, Node, Node];
        const first = left.value(n, deeper);
        if (typeof first === 'string') {
            return first;
        }
        if (this.kind === '!') {
            return first === 0n ? 1n : 0n;
        }
        if (this.kind === '?') {
            return (first === 0n ? right : middle).value(n, deeper);
        }
        if (this.kind === '||' && first !== 0n) {
            return 1n;
        }
        if (this.kind === '&&' && first === 0n) {
            return 0n;
        }
        const second = middle.value(n, deeper);
        return typeof second === 'string' ? second : apply(this.kind, first, second);
    }

    /** Writes it, with a parenthesis only where C needs one. */
    toString(): string {
        const [left, middle, right] = this.operands as [Node, Node, Node];
        switch (this.kind) {
            case 'n':
                return 'n';
            case 'number':
                return this.number.toString();
            case '!':
                return `!${left.within(left.level < NOT)}`;
            case '?':
                return `${left.within(left.level === CHOICE)} ? ${String(middle)} : ${String(right)}`;
            default:
                return `${left.within(left.level < this.level)} ${this.kind} ${middle.within(middle.level <= this.level)}`;
        }
    }

    within(parenthesised: boolean): string {
        return parenthesised ? `(${String(this)})` : String(this);
    }
}

/** The pieces of `bytes` between each `separator`, each with the place it begins at. */
function pieces(bytes: Uint8Array, separator: number): [Uint8Array, number][] {
    const found: [Uint8Array, number][] = [];
    let start = 0;
    for (const [at, byte] of bytes.entries()) {
        if (byte === separator) {
            found.push([bytes.subarray(start, at), start]);
            start = at + 1;
        }
    }
    found.push([bytes.subarray(start), start]);
    return found;
}

/** The value of an operator for two values. A truth is 1 and a falsehood 0. */
function apply(operator: string, left: bigint, right: bigint): Evaluated {
    const truth = (is: boolean): bigint => (is ? 1n : 0n);
    switch (operator) {
        // The left operand of these decided where it could, so the right one is the answer.
        case '||':
        case '&&':
            return truth(right !== 0n);
        case '==':
            return truth(left === right);
        case '!=':
            return truth(left !== right);
        case '<':
            return truth(left < right);
        case '>':
            return truth(left > right);
        case '<=':
            return truth(left <= right);
        case '>=':
            return truth(left >= right);
        case '+':
            return BigInt.asUintN(64, left + right);
        case '-':
            return BigInt.asUintN(64, left - right);
        case '*':
            return BigInt.asUintN(64, left * right);
        case '/':
            return right === 0n ? 'division_by_zero' : left / right;
        default:
            return right === 0n ? 'division_by_zero' : left % right;
    }
}

/** The number `digits` writes in decimal, or nothing where it is past 64 bits. */
export function u64(digits: string): bigint | undefined {
    const number = BigInt(digits);
    return number > MOST_U64 ? undefined : number;
}

/** How many of the bytes from `at` are among `wanted`. */
function span(bytes: Uint8Array, at: number, wanted: (byte: number) => boolean): number {
    let end = at;
    while (end < bytes.length && wanted(item(bytes, end, 0))) {
        end++;
    }
    return end - at;
}

function isBlank(byte: number): boolean {
    return byte === SPACE || byte === TAB;
}

/**
 * What is wrong with a header, and the bytes of what the caller gave that it is about, before the
 * line they are on is counted: reading stops at the first, so its line is counted once, by
 * {@link placed}.
 */
class Fault extends Error {
    readonly kind: FormsErrorKind;
    readonly start: number;
    readonly end: number;
    readonly expected: PluralFormsExpected | undefined;

    constructor(
        kind: FormsErrorKind,
        start: number,
        end: number,
        expected: PluralFormsExpected | undefined,
    ) {
        super(kind);
        this.kind = kind;
        this.start = start;
        this.end = end;
        this.expected = expected;
    }
}

function unreadable(
    kind: FormsErrorKind,
    start: number,
    end: number,
    expected?: PluralFormsExpected,
): Fault {
    return new Fault(kind, start, end, expected);
}

/**
 * What `read` reads, with what refuses it placed in `text`, which it was read from: on the line
 * `\n` ends, as gettext splits a header into its fields.
 */
function placed<T>(text: Uint8Array, read: () => T): T {
    try {
        return read();
    } catch (thrown) {
        if (!(thrown instanceof Fault)) {
            throw thrown;
        }
        const { kind, start, end, expected } = thrown;
        const place = new Place(start, lineAt(text, start, false));
        throw new Unreadable({ kind, place, start, end, expected });
    }
}

/** Reads the expression of a `Plural-Forms` header, from its first byte to its last. */
class Parser {
    /** Where the next byte is. */
    #at = 0;
    /** How many nodes were read. */
    #nodes = 0;
    /** How many parentheses, `!` and `?` are open. */
    #open = 0;
    readonly #text: Uint8Array;
    /** Where the text is in what the caller gave, so that a place is in that. */
    readonly #base: number;

    private constructor(text: Uint8Array, base: number) {
        this.#text = text;
        this.#base = base;
    }

    /** Reads all of `text`, which begins at `base` in what the caller gave. */
    static read(text: Uint8Array, base: number): Node {
        const parser = new Parser(text, base);
        // A choice passes over the blanks after it.
        const node = parser.#choice();
        if (parser.#at < text.length) {
            throw parser.#expected('operator');
        }
        return node;
    }

    /** Passes over space and tab, the blanks gettext passes over. */
    #blank(): void {
        this.#at += span(this.#text, this.#at, isBlank);
    }

    /** Whether `wanted` is next. */
    #sees(wanted: string): boolean {
        for (let at = 0; at < wanted.length; at++) {
            if (this.#text[this.#at + at] !== wanted.codePointAt(at)) {
                return false;
            }
        }
        return true;
    }

    /** Passes over `wanted`, one byte, when it is next. */
    #eat(wanted: string): boolean {
        if (!this.#sees(wanted)) {
            return false;
        }
        this.#at++;
        return true;
    }

    #error(kind: FormsErrorKind, start: number, end: number): Fault {
        return unreadable(kind, this.#base + start, this.#base + end);
    }

    /** The error that something else should be next: at its next character, or at the end. */
    #expected(expected: PluralFormsExpected): Fault {
        const wide = this.#at < this.#text.length ? width(item(this.#text, this.#at, 0)) : 0;
        const at = this.#base + this.#at;
        return unreadable('syntax_error', at, at + wide, expected);
    }

    /** Counts the node from `at` to where reading is. */
    #count(at: number): void {
        if (++this.#nodes > MOST_NODES) {
            throw this.#error('too_many', at, this.#at);
        }
    }

    /** Opens the `(`, `!` or `?` at `at`. */
    #enter(at: number): void {
        if (++this.#open > MOST_OPEN) {
            throw this.#error('too_deep', at, at + 1);
        }
    }

    /**
     * `a ? b : c`, or what binds more tightly. A `?` is open until its last branch is read. Each of
     * them ends where an operator would be looked for, past the blanks after it, so it is the same of
     * a choice.
     */
    #choice(): Node {
        const condition = this.#binary(1);
        const at = this.#at;
        if (!this.#eat('?')) {
            return condition;
        }
        this.#count(at);
        this.#enter(at);
        const then = this.#choice();
        if (!this.#eat(':')) {
            throw this.#expected('colon');
        }
        const otherwise = this.#choice();
        this.#open--;
        return new Node('?', CHOICE, 0n, [condition, then, otherwise]);
    }

    /** The operators of `level` and those that bind more tightly, grouped from the left. */
    #binary(level: number): Node {
        let left = this.#unary();
        for (;;) {
            this.#blank();
            const found = OPERATORS.find(
                ([written, binds]) => binds >= level && this.#sees(written),
            );
            if (found === undefined) {
                return left;
            }
            const [written, binds] = found;
            const at = this.#at;
            this.#at += written.length;
            this.#count(at);
            const right = this.#binary(binds + 1);
            left = new Node(written, binds, 0n, [left, right]);
        }
    }

    /** `!a`, `(a)`, `n` or a number. A `!` is open until its operand is read, and a `(` until its `)`. */
    #unary(): Node {
        this.#blank();
        const at = this.#at;
        if (this.#sees('!') && !this.#sees('!=')) {
            this.#at++;
            this.#count(at);
            this.#enter(at);
            const inner = this.#unary();
            this.#open--;
            return new Node('!', NOT, 0n, [inner]);
        }
        if (this.#eat('(')) {
            this.#enter(at);
            const inner = this.#choice();
            if (!this.#eat(')')) {
                throw this.#expected('close');
            }
            this.#open--;
            return inner;
        }
        if (this.#eat('n')) {
            this.#count(at);
            return new Node('n', LEAF);
        }
        const digits = span(this.#text, at, isDigit);
        if (digits === 0) {
            throw this.#expected('operand');
        }
        this.#at += digits;
        this.#count(at);
        const number = u64(lossy(this.#text.subarray(at, this.#at)));
        if (number === undefined) {
            throw this.#error('too_large', at, this.#at);
        }
        return new Node('number', LEAF, number);
    }
}

/** The fields that were read so far. */
interface Fields {
    nplurals?: number;
    plural?: Node;
}

/** A `Plural-Forms` that was read. */
export class Forms {
    readonly nplurals: number;
    readonly #plural: Node;

    private constructor(nplurals: number, plural: Node) {
        this.nplurals = nplurals;
        this.#plural = plural;
    }

    static parse(value: Uint8Array): Forms {
        return placed(value, () => Forms.#read(value, 0));
    }

    /**
     * The `Plural-Forms` of a PO header, one `Name: value` field to a line, its name matched without
     * regard to case, and nothing where it has none.
     */
    static fromHeader(header: Uint8Array): Forms | undefined {
        return placed(header, () => Forms.#header(header));
    }

    /** The `Plural-Forms` of `header`, if it has one. */
    static #header(header: Uint8Array): Forms | undefined {
        let found: Forms | undefined;
        for (const [line, at] of pieces(header, 0x0a)) {
            if (!line.includes(0x3a)) {
                continue;
            }
            const colon = line.indexOf(0x3a);
            const before = span(line, 0, isBlank);
            // A name of blanks alone is passed back over to the start, and is empty.
            let after = colon;
            while (isBlank(item(line, after - 1, 0))) {
                after--;
            }
            const name = lossy(line.subarray(before, after));
            if (lower(name) !== 'plural-forms') {
                continue;
            }
            if (found !== undefined) {
                throw unreadable('duplicate_field', at + before, at + after);
            }
            found = Forms.#read(line.subarray(colon + 1), at + colon + 1);
        }
        return found;
    }

    /** Reads `value`, which begins at `base` in what the caller gave. */
    static #read(value: Uint8Array, base: number): Forms {
        if (value.length > MOST_FORMS_BYTES) {
            throw unreadable('too_long', base, base + value.length);
        }
        const fields: Fields = {};
        for (const [field, start] of pieces(value, 0x3b)) {
            Forms.#field(field, base + start, fields);
        }
        const end = base + value.length;
        if (fields.nplurals === undefined) {
            throw unreadable('missing_nplurals', end, end);
        }
        if (fields.plural === undefined) {
            throw unreadable('missing_plural', end, end);
        }
        return new Forms(fields.nplurals, fields.plural);
    }

    /** Reads the field between two `;`, which begins at `base`. */
    static #field(field: Uint8Array, base: number, fields: Fields): void {
        const expected = (what: PluralFormsExpected, at: number): Fault =>
            unreadable(
                'syntax_error',
                base + at,
                base + at + (at < field.length ? width(item(field, at, 0)) : 0),
                what,
            );
        const start = span(field, 0, isBlank);
        if (start === field.length) {
            return;
        }
        const end = start + span(field, start, (byte) => byte !== 0x3d && !isBlank(byte));
        if (end === start) {
            throw expected('field_name', start);
        }
        if (field[end] !== 0x3d) {
            throw expected('equals', end);
        }
        const name = lossy(field.subarray(start, end));
        if (name !== 'nplurals' && name !== 'plural') {
            throw unreadable('unknown_field', base + start, base + end);
        }
        if (fields[name] !== undefined) {
            throw unreadable('duplicate_field', base + start, base + end);
        }
        const equals = end + 1;
        if (name === 'plural') {
            fields.plural = Parser.read(field.subarray(equals), base + equals);
            return;
        }
        const first = equals + span(field, equals, isBlank);
        const last = first + span(field, first, isDigit);
        if (last === first) {
            throw expected('number', first);
        }
        const after = last + span(field, last, isBlank);
        if (after < field.length) {
            throw expected('semicolon', after);
        }
        const digits = lossy(field.subarray(first, last)).replace(/^0+/, '');
        if (digits.length !== 1 || Number(digits) > MOST_FORMS) {
            throw unreadable('forms_out_of_range', base + first, base + last);
        }
        fields.nplurals = Number(digits);
    }

    /** The value of the expression for `count`, or why it has none. */
    evaluate(count: bigint): Evaluated {
        return this.#plural.value(count, EVALUATED_DEPTH);
    }

    /**
     * The form that goes with `count`, as gettext chooses it: the value of the expression, or the
     * first form where it has none or it is not below `nplurals`.
     */
    form(count: bigint): number {
        const value = this.evaluate(count);
        return typeof value === 'bigint' && value < BigInt(this.nplurals) ? Number(value) : 0;
    }

    /** The value of the field, with a space after each `;`, and the expression with the parentheses C needs and no others. */
    toString(): string {
        return `nplurals=${this.nplurals}; plural=${String(this.#plural)};`;
    }

    /**
     * Which CLDR cardinal categories of `locale` each form is for, and where the header and CLDR
     * disagree.
     *
     * gettext numbers the forms of a message, and CLDR names them. The two are matched by counting:
     * each count from 0 to 1000, and the first whole number CLDR gives for each of the locale's
     * categories, such as the million of `many` in French. Each count goes in the form gettext
     * chooses for it and has the category CLDR gives it, and so the form is for that category. A
     * count is whole, so a category for fractions alone is the category of no form.
     */
    categories(locale: Tag): FormMapping {
        const rules = Plural.cardinal(locale);
        const counts: number[] = Array.from({ length: COUNTED + 1 }, (_, count) => count);
        for (const [, first] of rules.categories()) {
            if (/^\d+$/.test(first)) {
                counts.push(Number(first));
            }
        }
        const byForm: Set<Category>[] = Array.from({ length: this.nplurals }, () => new Set());
        const byCategory = new Map<Category, Set<number>>();
        let unevaluable: FormFinding | undefined;
        let outOfRange: FormFinding | undefined;
        for (const count of counts) {
            const category = rules.category(Decimal.integer(String(count)));
            const value = this.evaluate(BigInt(count));
            if (typeof value === 'string') {
                unevaluable ??= { kind: 'unevaluable', count: String(count), error: value };
            } else if (value >= BigInt(this.nplurals)) {
                outOfRange ??= {
                    kind: 'out_of_range',
                    count: String(count),
                    value: value.toString(),
                };
            }
            const form = this.form(BigInt(count));
            byForm[form]?.add(category);
            const forms = byCategory.get(category) ?? new Set();
            forms.add(form);
            byCategory.set(category, forms);
        }
        const forms = byForm.map((categories) => CATEGORIES.filter((one) => categories.has(one)));
        const findings: FormFinding[] = [unevaluable, outOfRange].filter(
            (finding) => finding !== undefined,
        );
        for (const [form, categories] of forms.entries()) {
            if (categories.length === 0) {
                findings.push({ kind: 'unused_form', form });
            } else if (categories.length > 1) {
                findings.push({ kind: 'shared_form', form, categories });
            }
        }
        for (const category of CATEGORIES) {
            const within = [...(byCategory.get(category) ?? [])].sort((one, other) => one - other);
            if (within.length > 1) {
                findings.push({ kind: 'split_category', category, forms: within });
            }
        }
        const names = forms.map((categories, form) => named(forms, categories, form));
        return { forms, names, findings, agrees: findings.length === 0 };
    }
}

/**
 * The one category that names a form, as a variant of a message would: its only one, or `other`
 * when it is for several and `other` is among them, because a message's `other` is for every count
 * no variant names. None for a form that is for several and not `other`, for no count, or whose
 * name another form has too.
 */
function named(
    forms: readonly (readonly Category[])[],
    categories: readonly Category[],
    form: number,
): Category | null {
    // A form that is named by nothing is so whatever the others are.
    const name = nameOf(categories);
    return forms.some((categories, at) => at !== form && nameOf(categories) === name) ? null : name;
}

/** The category of these that a form would be named by. */
function nameOf(categories: readonly Category[]): Category | null {
    const [only] = categories;
    if (only !== undefined && categories.length === 1) {
        return only;
    }
    return categories.includes('other') ? 'other' : null;
}
