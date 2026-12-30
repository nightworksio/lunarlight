// The stdio transport: one message a line, in and out.
//
// A client writes each message as one line of UTF-8 to the server's standard input, and reads one a
// line from its standard output. A message holds no line end of its own. Nothing here reads or
// writes: the host hands over the bytes it read, and writes the lines it is given.

import { joined, textOf } from '@nightworksio/lunarlight-shared';
import { RPC_FAILURES, rpcReply } from '@nightworksio/lunarlight-json';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { McpError } from './error.ts';
import { Limits } from './limits.ts';

/** The byte a line ends at. */
const LINE_END = 0x0a;

/** The byte before a line end that is no part of its line. */
const CARRIAGE_RETURN = 0x0d;

/**
 * The lines of an input, taken as its bytes come, each within the bytes of a message. Its JSON and
 * what Node's inspector prints say how many bytes it holds, never what they say.
 */
export class Lines {
    #held: Uint8Array[] = [];
    #size = 0;
    readonly #most: number;
    /** Whether the line being read was refused as too long, so the rest of it is passed over. */
    #skipping = false;

    /** A reader of lines of at most the bytes `limits` give a message. */
    constructor(limits: Limits = new Limits()) {
        this.#most = limits.mostBytes();
    }

    /** How many bytes of a line not yet ended it holds. */
    held(): number {
        return this.#size;
    }

    /**
     * Takes `bytes` as they were read, and gives the lines they end, in order: each a message, or
     * the refusal of a line. A line ends at `\n`, a `\r` before it is no part of it, and an empty
     * line is passed over.
     *
     * A refusal is `too_large` for a line longer than a message may be, given once as it grows
     * past the bound, with the rest of the line passed over, and `not_utf8` for one that is no
     * UTF-8. The reader goes on with the next line after either.
     */
    feed(bytes: Uint8Array): (string | McpError)[] {
        const lines: (string | McpError)[] = [];
        let start = 0;
        bytes.forEach((byte, at) => {
            if (byte === LINE_END) {
                this.#take(bytes.subarray(start, at), lines);
                this.#end(lines);
                start = at + 1;
            }
        });
        this.#take(bytes.subarray(start), lines);
        return lines;
    }

    /**
     * The line the input ended in without a line end, where it holds one: a client that closes its
     * output may leave the last unended.
     */
    finish(): string | McpError | undefined {
        const lines: (string | McpError)[] = [];
        this.#end(lines);
        return lines[0];
    }

    /** How many bytes it holds, and whether it is passing over the rest of a line. */
    toJSON(): { readonly held: number; readonly skipping: boolean } {
        return { held: this.#size, skipping: this.#skipping };
    }

    /** Holds `part` of a line, or refuses the line into `lines` where it grows past the bound. */
    #take(part: Uint8Array, lines: (string | McpError)[]): void {
        if (this.#skipping) {
            return;
        }
        if (part.length > this.#most - this.#size) {
            this.#held = [];
            this.#size = 0;
            this.#skipping = true;
            lines.push(new McpError('too_large'));
            return;
        }
        // A copy: the host may read its next bytes into the same buffer.
        this.#held.push(part.slice());
        this.#size += part.length;
    }

    /** Ends the line held, and gives it to `lines` where it is a message. */
    #end(lines: (string | McpError)[]): void {
        if (this.#skipping) {
            this.#skipping = false;
            return;
        }
        const whole = joined(this.#held);
        this.#held = [];
        this.#size = 0;
        const line = whole.at(-1) === CARRIAGE_RETURN ? whole.subarray(0, -1) : whole;
        if (line.length > 0) {
            lines.push(textOf(line) ?? new McpError('not_utf8'));
        }
    }
}

inspectedAs(Lines, 'Lines', (one) => one.toJSON());

/**
 * `message` as the line an output takes: itself and a line end.
 *
 * @throws {McpError} `embedded_newline` where the message holds a line end of its own, which would
 * be read as two messages
 */
export function line(message: string): string {
    if (/[\n\r]/.test(message)) {
        throw new McpError('embedded_newline');
    }
    return `${message}\n`;
}

/**
 * The reply to a line that was refused as `error`, which names no request: one too long is
 * JSON-RPC's invalid request, as a session answers a message too long, and anything else its parse
 * error.
 */
export function refused(error: McpError): string {
    const failure =
        error.kind === 'too_large' ? RPC_FAILURES.invalidRequest : RPC_FAILURES.parseError;
    return rpcReply({ version: '2.0', id: null, error: failure });
}
