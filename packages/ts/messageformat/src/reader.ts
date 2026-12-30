// Reading a message from its first byte to its last.
import { lossy } from '@nightworksio/lunarlight-shared';

import { item, point, width } from './chars.ts';
import { type ErrorKind, type Expected, MessageError, Mistake } from './error.ts';
import type { Starts } from './place.ts';

/** A message read a character at a time, and the errors met in it. @internal */
export class Reader {
    /** Where the next character is, in bytes. */
    at = 0;
    readonly errors: MessageError[] = [];
    readonly bytes: Uint8Array;
    readonly length: number;
    /** Where the lines of the message start, for the place of an error. */
    readonly #starts: Starts;

    constructor(bytes: Uint8Array, starts: Starts) {
        this.bytes = bytes;
        this.length = bytes.length;
        this.#starts = starts;
    }

    /** The error `kind` about the bytes from `start` to `end`. */
    error(kind: ErrorKind, start: number, end: number, expected?: Expected): MessageError {
        return new MessageError(kind, this.#starts.place(start), end, expected);
    }

    /** The next character, or nothing at the end. */
    peek(): number | undefined {
        return this.at < this.length ? point(this.bytes, this.at) : undefined;
    }

    /** Passes over the next character, and answers it. */
    next(): number | undefined {
        const next = this.peek();
        if (next !== undefined) {
            this.at += width(item(this.bytes, this.at, 0));
        }
        return next;
    }

    /** Whether `wanted`, which is ASCII, is next. */
    sees(wanted: string): boolean {
        for (let at = 0; at < wanted.length; at++) {
            if (this.bytes[this.at + at] !== wanted.codePointAt(at)) {
                return false;
            }
        }
        return true;
    }

    /** Passes over `wanted` when it is next. */
    eat(wanted: string): boolean {
        if (!this.sees(wanted)) {
            return false;
        }
        this.at += wanted.length;
        return true;
    }

    /** The characters that are next for as long as they are `wanted`. */
    take(wanted: (code: number) => boolean): string {
        const start = this.at;
        while (this.at < this.length && wanted(point(this.bytes, this.at))) {
            this.at += width(item(this.bytes, this.at, 0));
        }
        return this.text(start, this.at);
    }

    /** The text from `start` to `end`. */
    text(start: number, end: number): string {
        return lossy(this.bytes.subarray(start, end));
    }

    /** Goes on reading at the next of `marks`, or at the end. */
    resume(marks: readonly string[]): void {
        while (!marks.some((mark) => this.sees(mark)) && this.next() !== undefined) {
            // Each character is passed over until a mark is next.
        }
    }

    /** Adds an error, unless it is the last one again: a message that ends too soon ends too soon for all that was open. */
    fail(error: MessageError): void {
        const last = this.errors.at(-1);
        if (last?.same(error) !== true) {
            this.errors.push(error);
        }
    }

    /** The error that something else should be next. */
    expected(expected: Expected): Mistake {
        const wide = this.at < this.length ? width(item(this.bytes, this.at, 0)) : 0;
        return new Mistake(this.error('syntax_error', this.at, this.at + wide, expected));
    }

    /** Passes over `wanted`, which must be next. */
    need(wanted: string, expected: Expected): void {
        if (!this.eat(wanted)) {
            throw this.expected(expected);
        }
    }
}
