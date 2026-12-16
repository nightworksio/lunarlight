// A file a generator writes, the comment each opens with, and the names a generator gives where it
// is asked for none.

/** The comment each file opens with, so that a reader knows where a change belongs. */
export const HEADER = 'Generated from a JSON Schema. Edit the schema, not this file.';

/** The name the document's type is given where the model names it nothing. */
export const ROOT = 'Root';

/**
 * The PHP namespace the classes are written in where none is asked for. A class of the global
 * namespace cannot be named as one of PHP's own classes is, which a model's type may well be.
 */
export const NAMESPACE = 'Types';

/**
 * A file a generator writes: where it goes, under the directory of the types, with `/` between its
 * parts, and what it says.
 */
export interface File {
    readonly path: string;
    readonly text: string;
}
