// Why a file cannot be read, the same kinds and words in every language.

import type { Kind } from './statement.ts';

/**
 * Why a file cannot be read. It says where, by a line or a limit, and never what the file holds.
 */
export class StatementError extends Error {
    override readonly name = 'StatementError';
    /** The name it has in every language. */
    readonly kind: Kind;

    constructor(kind: Kind, message: string) {
        super(message);
        this.kind = kind;
    }
}
