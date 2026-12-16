// What reads one line for the values under its keys.

import type { Entry } from './keys.ts';

/**
 * A reader of one line, as tags and flags each are: the line, the keys a value is under, and the
 * keys under which a name is a reference and no value, where they are read.
 */
export class LineReader {
    protected readonly line: Uint8Array;
    protected readonly keys: readonly Entry[];
    /** The keys under which a name is a reference, where they are read. */
    protected readonly references: readonly Entry[] | undefined;

    constructor(line: Uint8Array, keys: readonly Entry[], references?: readonly Entry[]) {
        this.line = line;
        this.keys = keys;
        this.references = references;
    }
}
