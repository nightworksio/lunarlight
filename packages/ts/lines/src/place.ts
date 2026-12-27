// Where a reader found a fault.

import type { Message } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';
import { type Ends, lineOf } from './split.ts';

/**
 * Where in a text something is wrong: the byte of its UTF-8, and the line it is on.
 *
 * A reader that refuses a text says where, and never what the text says there: a text may hold
 * anything its author wrote, a credential included, and an error is the thing most often printed. A
 * place is two numbers, so it may be printed anywhere. It is written `line 3`, and an error that
 * holds one starts its message with it: `line 3: the text ends early`.
 */
export class Place {
    /** The byte, from the start of the text. */
    readonly offset: number;
    /** The line, from 1. */
    readonly line: number;

    /** The place `offset` bytes in, on the line `line`. */
    constructor(offset: number, line: number) {
        this.offset = offset;
        this.line = line;
    }

    /**
     * The place `offset` bytes into `text`, on the line `ends` puts it on. An offset past the end is
     * kept as it is, on the last line: a reader that stops at a limit says where the limit is.
     */
    static of(text: string, ends: Ends, offset: number): Place {
        return new Place(offset, lineOf(text, ends, offset));
    }

    /** `line 3`. */
    toString(): string {
        return `line ${this.line}`;
    }
}

/**
 * `fault` on the line `line`, counted from 1: `line 3: ` and what it says, each a part of one
 * message, for a reader's error to say in the language of whoever reads it.
 */
export function onLine(line: number, fault: Message): Message {
    return messages.onLine(line, fault);
}
