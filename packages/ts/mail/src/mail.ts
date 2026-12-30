// The parts of a message written alone, and a message as `DATA` carries it.

import { byteLength, isControl, upperHex, utf8 } from '@nightworksio/lunarlight-shared';

import type { Mailbox } from './address.ts';
import { wellFormed } from './characters.ts';
import { MailError } from './error.ts';
import { Head, named } from './head.ts';

/** The most characters of a quoted-printable line, its soft line break's `=` among them (RFC 2045 §6.7, rule 5). */
export const MOST_QUOTED_LINE = 76;
/** The most bytes of a line of a message, its CRLF aside (RFC 5322 §2.1.1, RFC 5321 §4.5.3.1.6). */
export const MOST_LINE = 998;

/**
 * The field `name` holding `text` as unstructured text (RFC 5322 §3.2.5), ended by its CRLF: its
 * words as they are where it is printable ASCII that reads as nothing but itself and fits the
 * lines, else as encoded-words. A `Subject` is written so.
 *
 * Every line break and control character in `text` is written encoded, so no text adds a field; a
 * caller that wants one line of a title makes it one with {@link oneLine} first. It throws a
 * `bad_field_name` {@link MailError} where `name` is not printable ASCII without a colon, of at
 * most 77 bytes.
 */
export function unstructuredField(name: string, text: string): string {
    if (!named(name)) {
        throw new MailError('bad_field_name');
    }
    const head = new Head();
    head.start(name);
    head.unstructured(wellFormed(text));
    head.end();
    return head.text;
}

/**
 * The field `name` listing `mailboxes`, ended by its CRLF: each a name-addr (RFC 5322 §3.4),
 * joined by commas and folded after them. A `To`, a `Cc` or a `Reply-To` is written so. It throws
 * `bad_field_name` as {@link unstructuredField} does, and `no_recipient` where `mailboxes` is
 * empty, as a field lists at least one.
 */
export function addressField(name: string, mailboxes: readonly Mailbox[]): string {
    if (!named(name)) {
        throw new MailError('bad_field_name');
    }
    if (mailboxes.length === 0) {
        throw new MailError('no_recipient');
    }
    const head = new Head();
    head.listed(name, mailboxes);
    return head.text;
}

/**
 * `text` in the quoted-printable encoding (RFC 2045 §6.7): each of its lines, ended by CR LF, LF
 * or CR, written as a line ended by CRLF; every byte but printable ASCII other than `=`, and a
 * space or tab that does not end its line, written `=XX`; a line longer than
 * {@link MOST_QUOTED_LINE} broken by soft line breaks.
 *
 * The encoding holds no `=` that is not followed by two hexadecimal digits or a line break, so it
 * never holds `=_`, which a message's boundary begins with, and no body holds the boundary.
 */
export function quotedPrintable(text: string): string {
    let written = '';
    for (const line of lines(text)) {
        const bytes = utf8(line);
        let width = 0;
        bytes.forEach((byte, at) => {
            const last = at === bytes.length - 1;
            const encoded = literal(byte, last)
                ? String.fromCodePoint(byte)
                : `=${upperHex(byte, 2)}`;
            const room = last ? MOST_QUOTED_LINE : MOST_QUOTED_LINE - 1;
            if (width + encoded.length > room) {
                written += '=\r\n';
                width = 0;
            }
            written += encoded;
            width += encoded.length;
        });
        written += '\r\n';
    }
    return written;
}

/**
 * Whether quoted-printable writes `byte` as itself: printable ASCII but `=`, and a space or a tab
 * that does not end its line.
 */
function literal(byte: number, last: boolean): boolean {
    if (byte === 0x3d) {
        return false;
    }
    if (byte === 0x20 || byte === 0x09) {
        return !last;
    }
    return byte >= 0x21 && byte <= 0x7e;
}

/** The lines of `text`, each ended by CR LF, LF or CR or by the end of the text; a text ending in a line break ends with the line it ends. */
function lines(text: string): string[] {
    const split = text.split(/\r\n|\r|\n/);
    if (split.length > 1 && split.at(-1) === '') {
        split.pop();
    }
    return split;
}

const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/** `at` as RFC 5322 §3.3 writes a date, in UTC as `+0000`, such as `Fri, 21 Nov 1997 15:55:06 +0000`. */
export function date(at: Date): string {
    const two = (value: number) => String(value).padStart(2, '0');
    return (
        `${String(DAYS[at.getUTCDay()])}, ${two(at.getUTCDate())} ${String(MONTHS[at.getUTCMonth()])} ` +
        `${String(at.getUTCFullYear()).padStart(4, '0')} ${two(at.getUTCHours())}:${two(at.getUTCMinutes())}:` +
        `${two(at.getUTCSeconds())} +0000`
    );
}

/** `text` as one line: every run of whitespace one space, every other control character removed, no space at either end. */
export function oneLine(text: string): string {
    return (
        wellFormed(text)
            // The empty words between two white spaces are dropped with those at either end.
            .split(/\p{White_Space}/u)
            .map((word) =>
                Array.from(word)
                    .filter((character) => !isControl(Number(character.codePointAt(0))))
                    .join(''),
            )
            .filter((word) => word !== '')
            .join(' ')
    );
}

/**
 * `message` as `DATA` carries it: each line that starts with a dot written with one more, the last
 * line ended, and the line `.` after it (RFC 5321 §4.5.2).
 *
 * It throws a `bare_line_end` {@link MailError} where `message` holds a CR or an LF that is not
 * part of a CRLF pair, which one server reads as a line's end and another does not, so that a
 * message could end early on one and smuggle another after it; and `line_too_long` where a line is
 * longer than {@link MOST_LINE} bytes.
 */
export function stuffed(message: string): string {
    const pieces = wellFormed(message).split('\r\n');
    let out = '';
    for (const [at, line] of pieces.entries()) {
        if (/[\r\n]/.test(line)) {
            throw new MailError('bare_line_end');
        }
        if (byteLength(line) > MOST_LINE) {
            throw new MailError('line_too_long');
        }
        if (at === pieces.length - 1 && line === '') {
            break;
        }
        out += `${line.startsWith('.') ? '.' : ''}${line}\r\n`;
    }
    return `${out}.\r\n`;
}
