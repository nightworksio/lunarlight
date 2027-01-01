// What is wrong with a message or a `Plural-Forms` header, and where; and why an expression has no
// value for a count.
import { onLine, type Place } from '@nightworksio/lunarlight-lines';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import type { Message, Said, Says, Sentence } from '@nightworksio/lunarlight-said';

import {
    EVALUATED_DEPTH,
    MOST_CALLS,
    MOST_DEPTH,
    MOST_FORMS,
    MOST_FORMS_BYTES,
    MOST_NODES,
    MOST_OPEN,
} from './bounds.ts';
import * as messages from './messages.ts';
import type { Starts } from './place.ts';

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

/** What should be at a place of a message, by its name, which is the Rust crate's. */
export type Expected =
    | 'argument_name'
    | 'comma_or_close'
    | 'type'
    | 'comma_and_cases'
    | 'plural_or_select'
    | 'number_under_hundred'
    | 'number'
    | 'case_or_close'
    | 'nested'
    | 'close'
    | 'end'
    | 'declaration_or_pattern'
    | 'variable'
    | 'space'
    | 'equals'
    | 'expression'
    | 'space_and_variable'
    | 'space_and_variant'
    | 'space_or_pattern'
    | 'escape'
    | 'close_pattern'
    | 'function'
    | 'name'
    | 'value'
    | 'close_quote';

/** What each says, as a part of a sentence. */
const EXPECTED: Readonly<Record<Expected, () => Message>> = {
    argument_name: messages.expectedArgumentName,
    comma_or_close: messages.expectedCommaOrClose,
    type: messages.expectedType,
    comma_and_cases: messages.expectedCommaAndCases,
    plural_or_select: messages.expectedPluralOrSelect,
    number_under_hundred: messages.expectedNumberUnderHundred,
    number: messages.expectedNumber,
    case_or_close: messages.expectedCaseOrClose,
    nested: messages.expectedNested,
    close: messages.expectedClose,
    end: messages.expectedEnd,
    declaration_or_pattern: messages.expectedDeclarationOrPattern,
    variable: messages.expectedVariable,
    space: messages.expectedSpace,
    equals: messages.expectedEquals,
    expression: messages.expectedExpression,
    space_and_variable: messages.expectedSpaceAndVariable,
    space_and_variant: messages.expectedSpaceAndVariant,
    space_or_pattern: messages.expectedSpaceOrPattern,
    escape: messages.expectedEscape,
    close_pattern: messages.expectedClosePattern,
    function: messages.expectedFunction,
    name: messages.expectedName,
    value: messages.expectedValue,
    close_quote: messages.expectedCloseQuote,
};

/** What each kind says, but a syntax error, which says what should be there. */
const SAID: Readonly<Record<Exclude<ErrorKind, 'syntax_error'>, () => Message>> = {
    too_long: messages.kindTooLong,
    too_deep: () => messages.kindTooDeep(MOST_DEPTH),
    variant_key_mismatch: messages.kindVariantKeyMismatch,
    missing_fallback_variant: messages.kindMissingFallbackVariant,
    missing_selector_annotation: messages.kindMissingSelectorAnnotation,
    duplicate_declaration: messages.kindDuplicateDeclaration,
    duplicate_option_name: messages.kindDuplicateOptionName,
    duplicate_variant: messages.kindDuplicateVariant,
    unresolved_variable: messages.kindUnresolvedVariable,
    unknown_function: messages.kindUnknownFunction,
    bad_selector: messages.kindBadSelector,
    bad_operand: messages.kindBadOperand,
    bad_option: messages.kindBadOption,
    bad_variant_key: messages.kindBadVariantKey,
    unsupported_operation: messages.kindUnsupportedOperation,
    too_many_calls: () => messages.kindTooManyCalls(MOST_CALLS),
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

/** What a problem says of each kind of error: what it means, and what to do. */
function explained(kind: ErrorKind): readonly [Sentence, Sentence] {
    switch (kind) {
        case 'unresolved_variable':
            return [messages.explainedTextWritten(), messages.explainedTextGiveValue()];
        case 'unknown_function':
        case 'bad_selector':
        case 'bad_operand':
        case 'bad_option':
        case 'bad_variant_key':
        case 'unsupported_operation':
            return [messages.explainedTextWritten(), messages.explainedTextCheckValues()];
        case 'too_long':
        case 'too_deep':
        case 'too_many_calls':
            return [messages.explainedTextTooMuch(), messages.explainedTextSplit()];
        default:
            return [messages.explainedTextUnwritten(), messages.explainedTextCorrect()];
    }
}

/**
 * Something that is wrong with a message, and where it is in its text: the {@link Place} of the
 * first byte it is about in UTF-8, which is the byte and its line, and the byte after the last. A
 * line ends at `\n`, `\r\n` or a lone `\r`. It never quotes the message, which may hold anything.
 */
export class MessageError implements Explain, Says {
    /** What is wrong, by the name it has in every language. */
    readonly kind: ErrorKind;
    /** The first byte it is about, and the line that byte is on. */
    readonly place: Place;
    /** The first byte it is about. */
    readonly start: number;
    /** The byte after the last it is about. */
    readonly end: number;
    /** What it says, after the line it is on: `line 3: `. */
    readonly message: string;
    /** What it says, in no language. */
    readonly said: Said;
    /** What should be here, for a syntax error. */
    readonly expected: Expected | undefined;
    readonly #message: Message;

    /** @internal */
    constructor(kind: ErrorKind, place: Place, end: number, expected?: Expected) {
        this.kind = kind;
        this.place = place;
        this.start = place.offset;
        this.end = end;
        this.expected = expected;
        const reason =
            expected === undefined
                ? SAID[kind as Exclude<ErrorKind, 'syntax_error'>]()
                : messages.kindSyntaxError(EXPECTED[expected]());
        this.#message = onLine(place.line, reason);
        this.message = this.#message.english;
        this.said = this.#message.said;
    }

    /**
     * @internal Whether it says what `other` says, of the same place. A syntax error alone says what
     * is expected, so two that expect the same are of one kind.
     */
    same(other: MessageError): boolean {
        return (
            this.expected === other.expected && this.start === other.start && this.end === other.end
        );
    }

    toString(): string {
        return this.message;
    }

    explain(code: Code): Problem {
        const [means, todo] = explained(this.kind);
        return Problem.saying(code, messages.explainedTextWhat(), means, todo).withDetail(
            this.#message,
        );
    }
}

/** The error `kind` of a text whose lines start at `starts`, about its bytes from `start` to `end`. */
export function errorAt(starts: Starts, kind: ErrorKind, start: number, end: number): MessageError {
    return new MessageError(kind, starts.place(start), end);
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

/** What should be at a place of a header, by its name, which is the Rust crate's. */
export type PluralFormsExpected =
    'field_name' | 'equals' | 'number' | 'semicolon' | 'operator' | 'colon' | 'close' | 'operand';

/** What each says, as a part of a sentence. */
const FORMS_EXPECTED: Readonly<Record<PluralFormsExpected, () => Message>> = {
    field_name: messages.pluralFormsExpectedFieldName,
    equals: messages.pluralFormsExpectedEquals,
    number: messages.pluralFormsExpectedNumber,
    semicolon: messages.pluralFormsExpectedSemicolon,
    operator: messages.pluralFormsExpectedOperator,
    colon: messages.pluralFormsExpectedColon,
    close: messages.pluralFormsExpectedClose,
    operand: messages.pluralFormsExpectedOperand,
};

/** What each kind says, but a syntax error, which says what should be there. */
const FORMS_SAID: Readonly<Record<Exclude<FormsErrorKind, 'syntax_error'>, () => Message>> = {
    too_long: () => messages.pluralFormsTooLong(MOST_FORMS_BYTES),
    too_many: () => messages.pluralFormsTooMany(MOST_NODES),
    too_deep: () => messages.pluralFormsTooDeep(MOST_OPEN),
    too_large: messages.pluralFormsTooLarge,
    forms_out_of_range: () => messages.pluralFormsFormsOutOfRange(MOST_FORMS),
    unknown_field: messages.pluralFormsUnknownField,
    duplicate_field: messages.pluralFormsDuplicateField,
    missing_nplurals: messages.pluralFormsMissingNplurals,
    missing_plural: messages.pluralFormsMissingPlural,
};

/**
 * Something that is wrong with a `Plural-Forms` header, and where: the {@link Place} of its first
 * byte, whose line ends at `\n` or `\r\n` as gettext splits a header into its fields, and the byte
 * after the last. What is missing has the empty place after the last byte.
 */
export interface FormsError {
    readonly kind: FormsErrorKind;
    /** The first byte it is about, and the line that byte is on. */
    readonly place: Place;
    /** The first byte it is about. */
    readonly start: number;
    /** The byte after the last it is about. */
    readonly end: number;
    /** What should be here, for a syntax error. */
    readonly expected?: PluralFormsExpected | undefined;
}

/**
 * A message, or a `Plural-Forms` header, that cannot be read. Its message names the first error,
 * and its kind is that error's.
 */
export class Unreadable extends Error implements Explain, Says {
    override readonly name = 'Unreadable';
    /** What it says, in no language. */
    readonly said: Said;
    /** The kind of the first error. */
    readonly kind: ErrorKind | FormsErrorKind;
    /**
     * Every error, in the order they are written, each its kind, its place, which is the first
     * byte it is about in UTF-8 and the line that byte is on, and the byte after the last. A header
     * has one.
     */
    readonly errors: readonly (MessageError | FormsError)[];
    /** What is wrong with a header, and nothing where it is a message. */
    readonly #forms: Message | undefined;

    /** @internal */
    constructor(errors: readonly MessageError[] | FormsError) {
        const forms = Array.isArray(errors) ? undefined : (errors as FormsError);
        const all = forms === undefined ? (errors as readonly MessageError[]) : [forms];
        const [first] = all as readonly [MessageError | FormsError];
        const message = forms === undefined ? undefined : formsMessage(forms);
        super(message === undefined ? (first as MessageError).message : message.english);
        this.said = message === undefined ? (first as MessageError).said : message.said;
        this.kind = first.kind;
        this.errors = all;
        this.#forms = message;
    }

    explain(code: Code): Problem {
        if (this.#forms === undefined) {
            return (this.errors[0] as MessageError).explain(code);
        }
        return Problem.saying(
            code,
            messages.explainedHeaderWhat(),
            messages.explainedHeaderMeans(),
            messages.explainedHeaderTodo(),
        ).withDetail(this.#forms);
    }
}

function formsMessage(error: FormsError): Message {
    const reason =
        error.expected === undefined
            ? FORMS_SAID[error.kind as Exclude<FormsErrorKind, 'syntax_error'>]()
            : messages.pluralFormsSyntaxError(FORMS_EXPECTED[error.expected]());
    return onLine(error.place.line, reason);
}

/** Why a `Plural-Forms` expression has no value for a count, by the name it has in every language. */
export type EvaluationKind = 'division_by_zero' | 'too_deep';

/** A `Plural-Forms` expression that has no value for a count. gettext then takes the first form. */
export class Unevaluable extends Error implements Explain, Says {
    override readonly name = 'Unevaluable';
    /** What it says, in no language. */
    readonly said: Said;
    /** Why: `division_by_zero`, or `too_deep` where a node more than 100 deep is reached. */
    readonly kind: EvaluationKind;
    readonly #message: Message;

    /** @internal */
    constructor(kind: EvaluationKind) {
        const message =
            kind === 'too_deep'
                ? messages.evaluationTooDeep(EVALUATED_DEPTH)
                : messages.evaluationDivisionByZero();
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.#message = message;
    }

    explain(code: Code): Problem {
        return Problem.saying(
            code,
            messages.explainedEvaluationWhat(),
            messages.explainedEvaluationMeans(),
            messages.explainedEvaluationTodo(),
        ).withDetail(this.#message);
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
