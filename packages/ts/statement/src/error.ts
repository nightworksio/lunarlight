// Why a file cannot be read, the same kinds and words in every language.

import { KindedError, type Said } from '@nightworksio/lunarlight-said';

import type { Kind } from './statement.ts';

/**
 * Why a file cannot be read. It says where, by a line or a limit, and never what the file holds.
 */
export class StatementError extends KindedError<Kind> {
    override readonly name = 'StatementError';
    /** What it says, in no language, whichever reader refused the file. */
    declare readonly said: Said;
}
