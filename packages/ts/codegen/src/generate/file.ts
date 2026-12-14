// A file a generator writes, and the comment each opens with.

/** The comment each file opens with, so that a reader knows where a change belongs. */
export const HEADER = 'Generated from a JSON Schema. Edit the schema, not this file.';

/**
 * A file a generator writes: where it goes, under the directory of the types, with `/` between its
 * parts, and what it says.
 */
export interface File {
    readonly path: string;
    readonly text: string;
}
