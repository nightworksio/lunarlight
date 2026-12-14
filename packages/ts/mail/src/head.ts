// A message's header block, each field written whole: tokens joined by single spaces, a line
// folded before a token that would make it longer than RFC 5322 and RFC 2047 allow, and text that
// is not plain ASCII written as RFC 2047 encoded-words.

import { byteLength, upper, utf8 } from '@nightworksio/lunarlight-bytes';

import type { Mailbox } from './address.ts';
import { plain } from './characters.ts';

/** The most characters of a header line where the writer chooses where lines end (RFC 5322 §2.1.1). */
export const MOST_HEADER_LINE = 78;
/** The most characters of a header line holding an encoded-word (RFC 2047 §2). */
export const MOST_ENCODED_LINE = 76;
/** The most characters of one encoded-word (RFC 2047 §2). */
export const MOST_ENCODED_WORD = 75;
/** The most bytes of a field's name: the name and its colon fill at most one line. */
export const MOST_FIELD_NAME = 77;

const OPEN = '=?UTF-8?Q?';
const CLOSE = '?=';
/**
 * The most characters an encoded-word of one character takes after its space: its space, its
 * delimiters, and four bytes of UTF-8, each written `=XX`.
 */
const WIDEST = 1 + OPEN.length + 12 + CLOSE.length;

/** Whether `name` is a field's name: printable ASCII but the colon (RFC 5322 §2.2), of at most {@link MOST_FIELD_NAME} bytes. */
export function named(name: string): boolean {
    return /^[\x21-\x39\x3b-\x7e]{1,77}$/.test(name);
}

/** A header block being written, one field at a time. */
export class Head {
    #text = '';
    #width = 0;
    // Set as each field starts, which is before anything is written.
    #encoded!: boolean;

    /** Starts the field `name`, written until {@link Head.end}. */
    start(name: string): void {
        this.#text += `${name}:`;
        this.#width = name.length + 1;
        this.#encoded = false;
    }

    /** Ends the field. */
    end(): void {
        this.#text += '\r\n';
    }

    /** The field `name` listing `mailboxes`, where there are any. */
    listed(name: string, mailboxes: readonly Mailbox[]): void {
        if (mailboxes.length === 0) {
            return;
        }
        this.start(name);
        mailboxes.forEach((mailbox, at) => {
            this.mailbox(mailbox, at === mailboxes.length - 1);
        });
        this.end();
    }

    /** The header block written. */
    get text(): string {
        return this.#text;
    }

    /** `token` whole, after a space or a fold. */
    token(token: string): void {
        const most = this.#encoded ? MOST_ENCODED_LINE : MOST_HEADER_LINE;
        const length = byteLength(token);
        if (this.#width + 1 + length > most) {
            this.#fold();
        }
        this.#text += ` ${token}`;
        this.#width += 1 + length;
    }

    /**
     * `text` as encoded-words, `before` written ahead of the first of them and `after` behind the
     * last, each word sized so that the line it stands on holds it with both.
     */
    encoded(text: string, before = '', after = ''): void {
        const characters = Array.from(text);
        let ahead = before;
        let at = 0;
        while (at < characters.length) {
            const beside = ahead.length + after.length;
            if (this.#width + WIDEST + beside > MOST_ENCODED_LINE) {
                this.#fold();
            }
            const room = Math.min(MOST_ENCODED_WORD, MOST_ENCODED_LINE - this.#width - 1 - beside);
            let word = OPEN + qEncoded(String(characters[at]));
            at += 1;
            while (at < characters.length) {
                const written = qEncoded(String(characters[at]));
                if (word.length + written.length + CLOSE.length > room) {
                    break;
                }
                word += written;
                at += 1;
            }
            word = ahead + word + CLOSE + (at === characters.length ? after : '');
            ahead = '';
            this.#encoded = true;
            this.token(word);
        }
    }

    /**
     * `text` as unstructured text (RFC 5322 §3.2.5): its words as they are where it is printable
     * ASCII that reads as nothing but itself and fits the lines, else as encoded-words.
     */
    unstructured(text: string): void {
        const words = text.split(' ');
        if (plain(text) && words.every((word) => word !== '' && word.length < MOST_HEADER_LINE)) {
            for (const word of words) {
                this.token(word);
            }
        } else {
            this.encoded(text);
        }
    }

    /**
     * `mailbox` as a name-addr (RFC 5322 §3.4), its display name where it has one and its address
     * always between angle brackets, so no reader takes an address for an encoded-word.
     */
    mailbox(mailbox: Mailbox, last: boolean): void {
        if (mailbox.name !== undefined) {
            this.#phrase(mailbox.name);
        }
        this.token(`<${mailbox.address.toString()}>${last ? '' : ','}`);
    }

    /**
     * `name` as a phrase: a quoted string where it is printable ASCII that reads as nothing but
     * itself and fits a line, else encoded-words (RFC 2047 §5(3)). A name holds no quote or
     * backslash, so the quoted string needs no escape.
     */
    #phrase(name: string): void {
        const quoted = `"${name}"`;
        if (plain(name) && quoted.length < MOST_HEADER_LINE) {
            this.token(quoted);
        } else {
            this.encoded(name);
        }
    }

    #fold(): void {
        this.#text += '\r\n';
        this.#width = 0;
        this.#encoded = false;
    }
}

/**
 * `character` as Q-encoded text (RFC 2047 §4.2): letters, digits and `!*+-/` as themselves, which
 * RFC 2047 §5(3) allows in a phrase, a space as `_`, and every other byte as `=XX`.
 */
function qEncoded(character: string): string {
    let written = '';
    for (const byte of utf8(character)) {
        const text = String.fromCodePoint(byte);
        // One byte is one character.
        if (/[A-Za-z0-9!*+/-]/.test(text)) {
            written += text;
        } else if (byte === 0x20) {
            written += '_';
        } else {
            written += `=${hex(byte)}`;
        }
    }
    return written;
}

/** `byte` as two upper-case hexadecimal digits. */
export function hex(byte: number): string {
    return upper(byte.toString(16)).padStart(2, '0');
}
