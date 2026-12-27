// Why a file cannot be read, the same kinds and words in every language.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import type { Kind } from './statement.ts';

/**
 * Why a file cannot be read. It says where, by a line or a limit, and never what the file holds.
 */
export class StatementError extends Error implements Says {
    override readonly name = 'StatementError';
    /** The name it has in every language. */
    readonly kind: Kind;
    /** What it says, in no language, whichever reader refused the file. */
    readonly said: Said;

    constructor(kind: Kind, message: Message) {
        super(message.english);
        this.kind = kind;
        this.said = message.said;
    }
}
