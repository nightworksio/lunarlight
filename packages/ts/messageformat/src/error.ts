// What is wrong with a message or a `Plural-Forms` header, and where; and why an expression has no
// value for a count.
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';

/**
 * What is wrong with a message, by the name it has in every language. The first three and the
 * six after them are found when a message is read, and the others when it is written. Most have
 * the names MF2 gives them.
 */
export type ErrorKind =
    | 'too_long'
    | 'too_deep'
    | 'syntax_error'
    | 'variant_key_mismatch'
    | 'missing_fallback_variant'
    | 'missing_selector_annotation'
    | 'duplicate_declaration'
    | 'duplicate_option_name'
    | 'duplicate_variant'
    | 'unresolved_variable'
    | 'unknown_function'
    | 'bad_selector'
    | 'bad_operand'
    | 'bad_option'
    | 'bad_variant_key'
    | 'unsupported_operation'
    | 'too_many_calls';

/** What each kind says, but a syntax error, which says what should be there. */
const WORDS: Readonly<Record<Exclude<ErrorKind, 'syntax_error'>, string>> = {
    too_long: 'the message is too long',
    too_deep: 'there are over 32 messages within each other',
    variant_key_mismatch: 'the variant does not have one key for each selector',
    missing_fallback_variant: 'no variant is there for every other value',
    missing_selector_annotation: 'nothing says how to choose by this variable',
    duplicate_declaration: 'the variable was declared or used before',
    duplicate_option_name: 'the option is there twice',
    duplicate_variant: 'another variant has the same keys',
    unresolved_variable: 'there is no value for the variable',
    unknown_function: 'there is no such function',
    bad_selector: 'nothing can be chosen by this value',
    bad_operand: 'the function cannot take this value',
    bad_option: 'the function cannot take these options',
    bad_variant_key: 'the key is none the selector chooses by',
    unsupported_operation: 'the function cannot do what its options ask',
    too_many_calls: "the message calls the application's functions over 64 times",
};

/**
 * What is wrong with what a function was asked, by MF2's names for the errors of a function: the
 * value, an option, the value as a selector, a key of a variant, or what is asked of it at all. The
 * other kinds are the reader's and the formatter's, which a function has no way to say.
 */
export type FunctionErrorKind =
    'bad_selector' | 'bad_operand' | 'bad_option' | 'bad_variant_key' | 'unsupported_operation';

/** The kinds a function fails by, in the order the Rust crate names them. */
const FUNCTION_KINDS: readonly FunctionErrorKind[] = [
    'bad_selector',
    'bad_operand',
    'bad_option',
    'bad_variant_key',
    'unsupported_operation',
];

/** Whether `name` is a kind a function fails by. */
export function isFunctionKind(name: string): name is FunctionErrorKind {
    return (FUNCTION_KINDS as readonly string[]).includes(name);
}

/**
 * Why one of the application's functions fails: one of MF2's five kinds of a function's error. A
 * function throws it, and the expression is written as its fallback, or, from `select`, no
 * variant is chosen by the value but the one for every value.
 */
export class FunctionError extends Error {
    /** What is wrong, by the name it has in every language. */
    readonly kind: FunctionErrorKind;

    /**
     * The failure of kind `kind`, whose message is the kind, as it is in every language: the
     * engine's words are the written message's own error's.
     *
     * @throws RangeError where it is no kind a function fails by
     */
    constructor(kind: FunctionErrorKind) {
        if (!isFunctionKind(kind)) {
            throw new RangeError(`${String(kind)} is no kind of error a function gives`);
        }
        super(kind);
        this.name = 'FunctionError';
        this.kind = kind;
    }
}

/** What it means that a message was written with errors. */
const WRITTEN = 'Its text is there, but a part of it may be missing or another than was meant.';

/** What a problem says of each kind of error: what it means, and what to do. */
function explained(kind: ErrorKind): readonly [string, string] {
    switch (kind) {
        case 'unresolved_variable':
            return [WRITTEN, 'Give the message a value for it.'];
        case 'unknown_function':
        case 'bad_selector':
        case 'bad_operand':
        case 'bad_option':
        case 'bad_variant_key':
        case 'unsupported_operation':
            return [WRITTEN, 'Check the values the message is given, and what it does with them.'];
        case 'too_long':
        case 'too_deep':
        case 'too_many_calls':
            return ['There is more in it than a message may have.', 'Make several messages of it.'];
        default:
            return ['Nothing is written of it.', 'Correct the message there.'];
    }
}

/**
 * Something that is wrong with a message, and where it is in its text: the first byte it is about
 * in UTF-8, and the one after the last. It never quotes the message, which may hold anything.
 */
export class MessageError implements Explain {
    /** What is wrong, by the name it has in every language. */
    readonly kind: ErrorKind;
    /** The first byte it is about. */
    readonly start: number;
    /** The byte after the last it is about. */
    readonly end: number;
    /** What it says, with the byte it is at. */
    readonly message: string;
    /** What should be here, for a syntax error. */
    readonly #expected: string | undefined;

    /** @internal */
    constructor(kind: ErrorKind, start: number, end: number, expected?: string) {
        this.kind = kind;
        this.start = start;
        this.end = end;
        this.#expected = expected;
        const reason = kind === 'syntax_error' ? `${String(expected)} should be here` : WORDS[kind];
        this.message = `${reason} (at byte ${start})`;
    }

    /**
     * @internal Whether it says what `other` says, of the same place. A syntax error alone says what
     * is expected, so two that expect the same are of one kind.
     */
    same(other: MessageError): boolean {
        return (
            this.#expected === other.#expected &&
            this.start === other.start &&
            this.end === other.end
        );
    }

    toString(): string {
        return this.message;
    }

    explain(code: Code): Problem {
        const [means, todo] = explained(this.kind);
        return new Problem(code, 'Something is wrong with the message.', means, todo, this.message);
    }
}

/**
 * What is wrong with a `Plural-Forms` header, by the name it has in every language.
 */
export type FormsErrorKind =
    | 'too_long'
    | 'too_many'
    | 'too_deep'
    | 'too_large'
    | 'syntax_error'
    | 'forms_out_of_range'
    | 'unknown_field'
    | 'duplicate_field'
    | 'missing_nplurals'
    | 'missing_plural';

const FORMS_WORDS: Readonly<Record<Exclude<FormsErrorKind, 'syntax_error'>, string>> = {
    too_long: 'the plural forms are longer than 5140 bytes',
    too_many: 'the expression has more than 256 nodes',
    too_deep: 'more than 32 parentheses, `!` and `?` are open at once',
    too_large: 'the number is too large',
    forms_out_of_range: 'nplurals is not from 1 to 6',
    unknown_field: 'the field is neither nplurals nor plural',
    duplicate_field: 'the field is there twice',
    missing_nplurals: 'nplurals is missing',
    missing_plural: 'plural is missing',
};

/** Something that is wrong with a `Plural-Forms` header, and where: what is missing has the empty place after the last byte. */
export interface FormsError {
    readonly kind: FormsErrorKind;
    readonly start: number;
    readonly end: number;
}

/**
 * A message, or a `Plural-Forms` header, that cannot be read. Its message names the first error,
 * and its kind is that error's.
 */
export class Unreadable extends Error implements Explain {
    override readonly name = 'Unreadable';
    /** The kind of the first error. */
    readonly kind: ErrorKind | FormsErrorKind;
    /**
     * Every error, in the order they are written, each its kind and its place: the first byte it
     * is about in UTF-8, and the one after the last. A header has one.
     */
    readonly errors: readonly (MessageError | FormsError)[];
    readonly #forms: boolean;

    /** @internal */
    constructor(errors: readonly MessageError[] | FormsError, expected?: string) {
        const forms = Array.isArray(errors) ? undefined : (errors as FormsError);
        const all = forms === undefined ? (errors as readonly MessageError[]) : [forms];
        const [first] = all as readonly [MessageError | FormsError];
        super(
            forms === undefined ? (first as MessageError).message : formsMessage(forms, expected),
        );
        this.kind = first.kind;
        this.errors = all;
        this.#forms = forms !== undefined;
    }

    explain(code: Code): Problem {
        if (!this.#forms) {
            return (this.errors[0] as MessageError).explain(code);
        }
        return new Problem(
            code,
            'The Plural-Forms header of the catalog cannot be read.',
            'gettext would take another form for some counts than the header means.',
            'Correct the header there.',
            this.message,
        );
    }
}

function formsMessage(error: FormsError, expected: string | undefined): string {
    const reason =
        error.kind === 'syntax_error'
            ? `${String(expected)} should be here`
            : FORMS_WORDS[error.kind];
    return `${reason} (at byte ${error.start})`;
}

/** Why a `Plural-Forms` expression has no value for a count, by the name it has in every language. */
export type EvaluationKind = 'division_by_zero' | 'too_deep';

/** A `Plural-Forms` expression that has no value for a count. gettext then takes the first form. */
export class Unevaluable extends Error implements Explain {
    override readonly name = 'Unevaluable';
    /** Why: `division_by_zero`, or `too_deep` where a node more than 100 deep is reached. */
    readonly kind: EvaluationKind;

    /** @internal */
    constructor(kind: EvaluationKind) {
        super(
            kind === 'too_deep'
                ? 'the expression is more than 100 nodes deep'
                : 'the expression divides by zero',
        );
        this.kind = kind;
    }

    explain(code: Code): Problem {
        return new Problem(
            code,
            'The Plural-Forms expression has no value for a count.',
            'gettext shows the first form for that count.',
            'Correct the expression of the header.',
            this.message,
        );
    }
}

/** @internal A message's error, thrown while it is read where the reader goes on after it. */
export class Mistake extends Error {
    readonly error: MessageError;

    constructor(error: MessageError) {
        super(error.message);
        this.error = error;
    }
}
