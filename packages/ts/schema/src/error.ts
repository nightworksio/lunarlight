// Why a schema is not taken, a check not finished or a model not read, and where, as the Rust
// crate says it.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** What is wrong, by the name it has in every language. */
export type Kind =
    | 'json'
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

/** What each kind says, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Kind, () => Message>> = {
    json: () => messages.kindJson(),
    untaken: () => messages.kindUntaken(),
    dialect: () => messages.kindDialect(),
    invalid: () => messages.kindInvalid(),
    pattern: () => messages.kindPattern(),
    remote: () => messages.kindRemote(),
    unresolved: () => messages.kindUnresolved(),
    duplicate: () => messages.kindDuplicate(),
    cycle: () => messages.kindCycle(),
    too_large: () => messages.kindTooLarge(),
    too_deep: () => messages.kindTooDeep(),
    too_much: () => messages.kindTooMuch(),
    unmodelled: () => messages.kindUnmodelled(),
};

/** Every kind, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Kind, string])[] = Object.entries(SAID).map(
    ([kind, message]) => [kind as Kind, message().english],
);

/** Where an error is: each part it names. */
export interface Place {
    /** The name of the document it is in, as the caller gave it. */
    readonly document?: string | undefined;
    /** The JSON Pointer of the place in the document. */
    readonly at?: string | undefined;
    /** The keyword it is about. */
    readonly keyword?: string | undefined;
    /** For a text that is not JSON, the byte it was refused at. */
    readonly offset?: number | undefined;
}

/** What an error of `kind` at `place` says: what is wrong, and where. */
function wrong(kind: Kind, { document, at = '', keyword, offset }: Place): Message {
    const what = SAID[kind]();
    if (document === undefined) {
        return offset === undefined
            ? messages.placeValue(what)
            : messages.placeValueByte(what, offset);
    }
    if (offset !== undefined) {
        return messages.placeSchemaByte(what, document, offset);
    }
    return keyword === undefined
        ? messages.placeSchema(what, document, at)
        : messages.placeKeyword(what, keyword, document, at);
}

/**
 * A schema that is not taken, a check that was not finished, or a model that was not read, with
 * where it is.
 *
 * The place is in a schema, which its author wrote: the name of its document and a JSON Pointer
 * within it. Of the value checked, an error names the byte it is at and nothing else, as a value
 * may hold a credential.
 */
export class SchemaError extends Error implements Says {
    override readonly name = 'SchemaError';
    /** The kind's name, the same in every language, and what a vector expects. */
    readonly kind: Kind;
    /** The name of the document it is in, or nothing where it is about the value checked. */
    readonly document: string | undefined;
    /**
     * The JSON Pointer of the place in the document: the keyword where it is about one, the schema
     * where it is about a whole schema. Empty for a text that is not JSON, and for the document's
     * own value.
     */
    readonly at: string;
    /** The keyword it is about, where it is about one. */
    readonly keyword: string | undefined;
    /** For a text that is not JSON, the byte it was refused at. */
    readonly offset: number | undefined;

    /**
     * What it says in no language. The document's name, the keyword and the place are private in
     * it, since a stranger may have written the schema.
     */
    readonly said: Said;

    /** @internal */
    constructor(kind: Kind, place: Place = {}) {
        const message = wrong(kind, place);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.document = place.document;
        this.at = place.at ?? '';
        this.keyword = place.keyword;
        this.offset = place.offset;
    }
}
