// Why a schema is not taken, a check not finished or a model not read, and where, as the Rust
// crate says it.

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
const WORDS: Readonly<Record<Kind, string>> = {
    json: 'the text is not JSON within the limits',
    untaken: 'the keyword is not one this reader takes',
    dialect: 'the schema is of another dialect than 2020-12',
    invalid: 'the keyword holds what it does not take',
    pattern: 'the pattern is not one this reader takes',
    remote: 'the reference names a document that was not handed over',
    unresolved: 'the reference names no schema of its document',
    duplicate: 'the name is given twice',
    cycle: 'the schema reaches itself without reading into the value',
    too_large: 'the schema is larger than the limits take',
    too_deep: 'the check nests deeper than the limits take',
    too_much: 'the check does more work than the limits take',
    unmodelled: 'the schema has no place in a model of types',
};

/** Every kind, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Kind, string])[] = Object.entries(WORDS) as [
    Kind,
    string,
][];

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

/**
 * A schema that is not taken, a check that was not finished, or a model that was not read, with
 * where it is.
 *
 * The place is in a schema, which its author wrote: the name of its document and a JSON Pointer
 * within it. Of the value checked, an error names the byte it is at and nothing else, as a value
 * may hold a credential.
 */
export class SchemaError extends Error {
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

    /** @internal */
    constructor(kind: Kind, place: Place = {}) {
        const { document, at = '', keyword, offset } = place;
        let where: string;
        if (offset === undefined) {
            where =
                document === undefined
                    ? ', in the value checked'
                    : `, in ${JSON.stringify(document)} at ${JSON.stringify(at)}`;
        } else {
            where =
                document === undefined
                    ? `, in the value checked at byte ${offset}`
                    : `, in ${JSON.stringify(document)} at byte ${offset}`;
        }
        super(WORDS[kind] + (keyword === undefined ? '' : `: \`${keyword}\``) + where);
        this.kind = kind;
        this.document = document;
        this.at = at;
        this.keyword = keyword;
        this.offset = offset;
    }
}
