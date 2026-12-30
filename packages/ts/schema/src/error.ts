// Why a schema is not taken, a check not finished or a model not read, and where, as the Rust
// crate says it.

import type { JsonError, Reason as JsonReason } from '@nightworksio/lunarlight-json';
import { Message, type Said, type Says } from '@nightworksio/lunarlight-said';

import type { Limits } from './limits.ts';
import * as messages from './messages.ts';

/**
 * What is wrong, by the name it has in every language: one of this package's own, or the reason the
 * json package names for a text that is not JSON, whose bounds are this package's `too_large` and
 * `too_deep`.
 */
export type Kind = Own | Exclude<JsonReason, 'too_large' | 'too_deep'>;

/** What is wrong, by a name of this package's own. */
type Own =
    | 'untaken'
    | 'dialect'
    | 'invalid'
    | 'pattern'
    | 'remote'
    | 'unresolved'
    | 'duplicate'
    | 'cycle'
    | 'too_large'
    | 'too_deep'
    | 'too_much'
    | 'unmodelled';

/** Which of the limits a schema, a document or a check passed, as the Rust crate's `Bound`. */
export type Bound = 'bytes' | 'depth' | 'documents' | 'schemas' | 'pattern' | 'digits' | 'nesting';

/** Every bound, in the order the Rust crate declares them. */
export const BOUNDS: readonly Bound[] = [
    'bytes',
    'depth',
    'documents',
    'schemas',
    'pattern',
    'digits',
    'nesting',
];

/** What each kind of this package's own says, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Own, (limit: number) => Message>> = {
    untaken: () => messages.kindUntaken(),
    dialect: () => messages.kindDialect(),
    invalid: () => messages.kindInvalid(),
    pattern: () => messages.kindPattern(),
    remote: () => messages.kindRemote(),
    unresolved: () => messages.kindUnresolved(),
    duplicate: () => messages.kindDuplicate(),
    cycle: () => messages.kindCycle(),
    too_large: (limit) => messages.kindTooLarge(limit),
    too_deep: (limit) => messages.kindTooDeep(limit),
    too_much: (limit) => messages.kindTooMuch(limit),
    unmodelled: () => messages.kindUnmodelled(),
};

/** Every kind of this package's own, in the order the Rust crate declares them. */
export const KINDS: readonly Own[] = Object.keys(SAID) as Own[];

/** What `kind` says, without where: `limit` is what was passed, for a kind that is a limit. */
export function says(kind: Own, limit = 0): string {
    return SAID[kind](limit).english;
}

/** The kinds that are a limit passed. */
const PAST: ReadonlySet<Kind> = new Set<Kind>(['too_large', 'too_deep', 'too_much']);

/** Where an error is: each part it names. */
export interface Place {
    /** The name of the document it is in, as the caller gave it. */
    readonly document?: string | undefined;
    /** The JSON Pointer of the place in the document. */
    readonly at?: string | undefined;
    /** The keyword it is about. */
    readonly keyword?: string | undefined;
    /** For a text the json package refuses, the byte it was refused at. */
    readonly offset?: number | undefined;
    /** For a text the json package refuses, the line it was refused on. */
    readonly line?: number | undefined;
}

/** A limit passed: which, where it names one, and what it is set to. */
export interface Past {
    readonly what?: Bound | undefined;
    readonly limit: number;
}

/** What an error of `kind` at `place` says, `fault` where the json package said it: what is wrong, and where. */
function wrong(fault: Message, { document, at = '', keyword, offset, line = 1 }: Place): Message {
    if (document === undefined) {
        return offset === undefined
            ? messages.placeValue(fault)
            : messages.placeValueByte(fault, line, offset);
    }
    if (offset !== undefined) {
        return messages.placeSchemaByte(fault, document, line, offset);
    }
    return keyword === undefined
        ? messages.placeSchema(fault, document, at)
        : messages.placeKeyword(fault, keyword, document, at);
}

/** What the json package's `error` says is wrong, without its line. */
function faultOf(error: JsonError): Message {
    const within = error.said.given.find(({ name }) => name === 'fault')?.argument;
    // The message is its line, then `: ` and what is wrong.
    const english = error.message.slice(error.message.indexOf(': ') + 2);
    return within?.kind === 'said'
        ? new Message(within.value.id, english, within.value.given)
        : new Message(error.said.id, english, error.said.given);
}

/**
 * A schema that is not taken, a check that was not finished, or a model that was not read, with
 * where it is.
 *
 * The place is in a schema, which its author wrote: the name of its document and a JSON Pointer
 * within it. Of a text the json package refuses, the value checked among them, an error names the
 * line and the byte it is at and nothing else, as a value may hold a credential.
 */
export class SchemaError extends Error implements Says {
    override readonly name = 'SchemaError';
    /** The kind's name, the same in every language, and what a vector expects. */
    readonly kind: Kind;
    /** The name of the document it is in, or nothing where it is about the value checked. */
    readonly document: string | undefined;
    /**
     * The JSON Pointer of the place in the document: the keyword where it is about one, the schema
     * where it is about a whole schema. Empty for a text the json package refuses, and for the
     * document's own value.
     */
    readonly at: string;
    /** The keyword it is about, where it is about one. */
    readonly keyword: string | undefined;
    /** For a text the json package refuses, the byte it was refused at, counted from 0. */
    readonly offset: number | undefined;
    /** For a text the json package refuses, the line it was refused on, counted from 1. */
    readonly line: number | undefined;
    /** For `too_large` and `too_deep`, which of the limits it passed. */
    readonly what: Bound | undefined;
    /** For `too_large`, `too_deep` and `too_much`, what the limit passed is set to. */
    readonly limit: number | undefined;

    /**
     * What it says in no language. The document's name, the keyword and the place are private in
     * it, since a stranger may have written the schema.
     */
    readonly said: Said;

    /** @internal `past` is the limit passed, `fault` what the json package said is wrong. */
    constructor(kind: Kind, place: Place = {}, past?: Past, fault?: Message) {
        const message = wrong(fault ?? SAID[kind as Own](past?.limit ?? 0), place);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.document = place.document;
        this.at = place.at ?? '';
        this.keyword = place.keyword;
        this.offset = place.offset;
        this.line = place.offset === undefined ? undefined : (place.line ?? 1);
        this.what = past?.what;
        this.limit = past?.limit;
    }

    /** Whether a limit was passed, which the caller may raise, rather than something being wrong. */
    isBound(): boolean {
        return PAST.has(this.kind);
    }

    /**
     * @internal The json package's refusal of the document named `document`, or of the value
     * checked where that is undefined, read within `limits`: its bounds as this package's own.
     */
    static json(error: JsonError, document: string | undefined, limits: Limits): SchemaError {
        const place = { document, offset: error.at, line: error.line };
        if (error.kind === 'too_large') {
            return new SchemaError('too_large', place, {
                what: 'bytes',
                limit: limits.mostBytes(),
            });
        }
        if (error.kind === 'too_deep') {
            return new SchemaError('too_deep', place, { what: 'depth', limit: limits.mostDepth() });
        }
        return new SchemaError(error.kind as Kind, place, undefined, faultOf(error));
    }
}
