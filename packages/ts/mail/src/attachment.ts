// A file a message carries beside its text: its media type, its name as RFC 2231 and RFC 2047
// write one, and its bytes in base64.

import { base64, utf8 } from '@nightworksio/lunarlight-bytes';

import { bytesOf, control, hides, plain, wellFormed } from './characters.ts';
import { MOST_FILENAME, MailError } from './error.ts';
import { Head, MOST_HEADER_LINE, hex } from './head.ts';

/** The most characters of a line of base64 (RFC 2045 §6.8). */
export const MOST_BASE64_LINE = 76;
/**
 * The boundary between a message's text and its attachments (RFC 2046 §5.1.3). It holds `=_`,
 * which neither base64 nor the quoted-printable encoding holds, and is no beginning of the
 * alternatives' boundary nor it of this, so no part holds either boundary.
 */
export const MIXED_BOUNDARY = '=_mixed';

/** The bytes of one line of base64: four characters for each three bytes. */
const LINE_BYTES = (MOST_BASE64_LINE / 4) * 3;
/** What starts a name in RFC 2231's extended form: its charset and an empty language. */
const EXTENDED = "UTF-8''";
/** A type and a subtype, each a restricted name of RFC 6838 §4.2. */
const TYPED = /^[A-Za-z0-9][A-Za-z0-9!#$&^_.+-]{0,126}\/[A-Za-z0-9][A-Za-z0-9!#$&^_.+-]{0,126}$/;

/**
 * A file a message carries, written as a part of its own after the text (RFC 2183): its media
 * type, its name, and its bytes in base64.
 *
 * Its name and its type are checked when it is made, so no name or type ends a line, closes a
 * parameter or names a boundary: no attachment adds a field or a part.
 */
export class Attachment {
    /** The name it is saved by. */
    readonly filename: string;
    /** Its media type, in lower case. */
    readonly mediaType: string;
    /** Its bytes. */
    readonly content: Uint8Array;

    private constructor(filename: string, mediaType: string, content: Uint8Array) {
        this.filename = filename;
        this.mediaType = mediaType;
        this.content = content;
    }

    /**
     * `content`, named `filename`, of the media type `mediaType`, such as `application/pdf`, which
     * is written in lower case.
     *
     * It throws a `bad_filename` {@link MailError} where `filename` is empty, `.` or `..`, longer
     * than {@link MOST_FILENAME} bytes, or holds a control character, a line separator, a quote, a
     * slash, a backslash or a character that hides or reorders text; and `bad_media_type` where
     * `mediaType` is not a type and a subtype of letters, digits and `!#$&-^_.+`, each started by a
     * letter or a digit, or is a `multipart` or `message` type, which a part in base64 is not
     * (RFC 2045 §6.4).
     */
    static of(filename: string, mediaType: string, content: Uint8Array): Attachment {
        const name = wellFormed(filename);
        if (!named(name)) {
            throw new MailError('bad_filename');
        }
        if (!TYPED.test(mediaType) || /^(multipart|message)\//i.test(mediaType)) {
            throw new MailError('bad_media_type');
        }
        return new Attachment(
            name,
            mediaType.replace(/[A-Z]/g, (capital) => capital.toLowerCase()),
            content,
        );
    }

    /**
     * The part it is written as: its `Content-Type` naming it as RFC 2047 writes a name, for the
     * readers that read a name nowhere else, its `Content-Disposition` naming it as RFC 2231 writes
     * one, its `Content-Transfer-Encoding`, a blank line, and its bytes in base64 in lines of
     * {@link MOST_BASE64_LINE} characters, each ended by CRLF.
     */
    part(): string {
        let body = '';
        for (let at = 0; at < this.content.length; at += LINE_BYTES) {
            body += `${base64(this.content.subarray(at, at + LINE_BYTES))}\r\n`;
        }
        return this.#fields() + body;
    }

    /** @internal The part's length in bytes, worked out before its base64 is. */
    get length(): number {
        const characters = Math.ceil(this.content.length / 3) * 4;
        const lines = Math.ceil(characters / MOST_BASE64_LINE);
        return this.#fields().length + characters + 2 * lines;
    }

    /** The part's fields and the blank line after them. */
    #fields(): string {
        const head = new Head();
        head.start('Content-Type');
        head.token(`${this.mediaType};`);
        const quoted = `name="${this.filename}"`;
        if (plain(this.filename) && quoted.length < MOST_HEADER_LINE) {
            head.token(quoted);
        } else {
            // RFC 2047 §5 keeps encoded-words out of a quoted string, and the readers that name a
            // file by this parameter alone decode them there all the same.
            head.encoded(this.filename, 'name="', '"');
        }
        head.end();
        head.start('Content-Disposition');
        head.token('attachment;');
        const disposed = `filename="${this.filename}"`;
        if (plain(this.filename) && disposed.length < MOST_HEADER_LINE) {
            head.token(disposed);
        } else {
            for (const segment of extended(this.filename)) {
                head.token(segment);
            }
        }
        head.end();
        head.start('Content-Transfer-Encoding');
        head.token('base64');
        head.end();
        return `${head.text}\r\n`;
    }
}

/**
 * Whether `filename` is the name of a file a reader saves: not empty, `.` or `..`, at most
 * {@link MOST_FILENAME} bytes, and no character that ends a line, closes a quoted string, names a
 * directory, or hides or reorders text.
 */
function named(filename: string): boolean {
    return (
        filename !== '' &&
        filename !== '.' &&
        filename !== '..' &&
        bytesOf(filename) <= MOST_FILENAME &&
        !control(filename) &&
        !/[\u2028\u2029"/\\]/.test(filename) &&
        !Array.from(filename).some(hides)
    );
}

/**
 * `filename` as the `filename*` parameter of RFC 2231 §3 and §4: its bytes in UTF-8, each but an
 * `attr-char` of RFC 5987 written `%XX`, in one segment where it fits a line and in numbered ones
 * where it does not, each holding whole characters and all but the last ended by `;`.
 */
function extended(filename: string): string[] {
    const encoded = Array.from(filename, percentEncoded);
    const whole = `filename*=${EXTENDED}${encoded.join('')}`;
    if (whole.length < MOST_HEADER_LINE) {
        return [whole];
    }
    const segments: string[] = [];
    let segment = `filename*0*=${EXTENDED}`;
    for (const character of encoded) {
        // A segment, its `;` and the space before it fill at most a line.
        if (segment.length + character.length + 2 > MOST_HEADER_LINE) {
            segments.push(`${segment};`);
            segment = `filename*${segments.length}*=`;
        }
        segment += character;
    }
    segments.push(segment);
    return segments;
}

/** `character` in UTF-8, each byte but an `attr-char` written `%XX`. */
function percentEncoded(character: string): string {
    let written = '';
    for (const byte of utf8(character)) {
        const text = String.fromCharCode(byte);
        written += /^[A-Za-z0-9!#$&+.^_`|~-]$/.test(text) ? text : `%${hex(byte)}`;
    }
    return written;
}
