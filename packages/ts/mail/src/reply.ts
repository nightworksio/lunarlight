// An SMTP server's replies, read from the bytes it sends as they arrive (RFC 5321 §4.2).

import { joined, lossy } from '@nightworksio/lunarlight-bytes';

import { MailError } from './error.ts';

/** The most bytes one reply may hold, every line's code, separator and line end counted. */
export const MOST_REPLY = 16_384;
/**
 * The most bytes one line of a reply may hold, its line end aside. RFC 5321 §4.5.3.1.5 bounds a
 * reply line at 512 bytes; servers write longer, and a reader that refused them would refuse
 * servers that work.
 */
export const MOST_REPLY_LINE = 2_048;
/** The most lines one reply may hold. */
export const MOST_REPLY_LINES = 128;

/** One reply of a server: its code, its enhanced status code where its first line gives one, and its lines' text. */
export interface Reply {
    /** The three-digit code, from 200 to 599. */
    readonly code: number;
    /** The enhanced status code the first line starts with, such as `5.7.8` (RFC 3463), where it starts with one. */
    readonly enhanced: string | undefined;
    /** The text of each line, after its code and its separator, each byte that is no UTF-8 replaced. */
    readonly lines: readonly string[];
}

/**
 * The bytes a server sent, read into replies as they complete.
 *
 * Each reply is at most {@link MOST_REPLY} bytes, every line's code, separator and line end
 * counted, in at most {@link MOST_REPLY_LINES} lines of at most {@link MOST_REPLY_LINE} bytes, so
 * a server that never ends a line or a reply is refused before it fills the memory.
 */
export class Replies {
    #buffered = new Uint8Array(0);
    #lines: string[] = [];
    #bytes = 0;
    #code: number | undefined;

    /** Takes `bytes`, the next the server sent. */
    take(bytes: Uint8Array): void {
        this.#buffered = joined([this.#buffered, bytes]);
    }

    /** Whether it holds bytes of no whole reply yet: what the server sent beyond the replies read. */
    get pending(): boolean {
        return this.#buffered.length > 0 || this.#lines.length > 0;
    }

    /**
     * The next whole reply, where the bytes taken complete one. It throws an `unreadable_reply`
     * {@link MailError} where a line holds no code from 200 to 599, or another code than the line
     * before it in its reply, and `reply_too_long` where a line or a reply is longer than is read.
     * After an error the bytes are no replies, and nothing more is read from them.
     */
    reply(): Reply | undefined {
        for (let end = lineEnd(this.#buffered); end >= 0; end = lineEnd(this.#buffered)) {
            if (end > MOST_REPLY_LINE) {
                throw new MailError('reply_too_long');
            }
            const line = lossy(this.#buffered.subarray(0, end));
            this.#buffered = this.#buffered.slice(end + 2);
            const parsed = /^([0-9]{3})([ -]|$)/.exec(line);
            const code = Number(parsed?.[1]);
            if (parsed === null || code < 200 || code > 599) {
                throw new MailError('unreadable_reply');
            }
            if (this.#code !== undefined && this.#code !== code) {
                throw new MailError('unreadable_reply');
            }
            this.#code = code;
            this.#bytes += end + 2;
            this.#lines.push(line.slice(4));
            if (this.#bytes > MOST_REPLY || this.#lines.length > MOST_REPLY_LINES) {
                throw new MailError('reply_too_long');
            }
            if (parsed[2] !== '-') {
                const lines = this.#lines;
                this.#code = undefined;
                this.#bytes = 0;
                this.#lines = [];
                return { code, enhanced: enhanced(String(lines[0])), lines };
            }
        }
        if (this.#buffered.length > MOST_REPLY_LINE) {
            throw new MailError('reply_too_long');
        }
        return undefined;
    }
}

/** Where the first CRLF of `bytes` starts, or -1 where none does. */
function lineEnd(bytes: Uint8Array): number {
    for (let at = 0; at + 1 < bytes.length; at += 1) {
        if (bytes[at] === 0x0d && bytes[at + 1] === 0x0a) {
            return at;
        }
    }
    return -1;
}

/**
 * The enhanced status code `text` starts with, where it starts with one: a class of 2, 4 or 5, a
 * subject and a detail of at most three digits each (RFC 3463 §2).
 */
function enhanced(text: string): string | undefined {
    const code = String(text.split(' ', 1)[0]);
    return /^[245]\.[0-9]{1,3}\.[0-9]{1,3}$/.test(code) ? code : undefined;
}
