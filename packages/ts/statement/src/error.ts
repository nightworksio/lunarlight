// Why a file cannot be read, the same kinds and words in every language.

import { Message, type Said } from '@nightworksio/lunarlight-said';

import type { Kind } from './statement.ts';

/**
 * Why a file cannot be read. It says where, by a line or a limit, and never what the file holds.
 */
export class StatementError extends Error {
    override readonly name = 'StatementError';
    /** The name it has in every language. */
    readonly kind: Kind;
    /**
     * What it says, in no language, or nothing where the wasm module refused the file: it hands over
     * the kind and the English alone.
     */
    readonly said: Said | undefined;

    constructor(kind: Kind, message: Message | string) {
        super(String(message));
        this.kind = kind;
        this.said = message instanceof Message ? message.said : undefined;
    }
}
