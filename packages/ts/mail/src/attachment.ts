// A file a message carries beside its text, or inside its HTML: its media type, its name as
// RFC 2231 and RFC 2047 write one, its content id where the HTML shows it, and its bytes in base64.

import { base64, utf8 } from '@nightworksio/lunarlight-bytes';

import { identified } from './address.ts';
import { bytesOf, control, hides, plain, wellFormed } from './characters.ts';
import { MOST_FILENAME, MailError } from './error.ts';
import { Head, MOST_HEADER_LINE, hex } from './head.ts';

/** The most characters of a line of base64 (RFC 2045 §6.8). */
export const MOST_BASE64_LINE = 76;
/**
 * The boundary between a message's text and its attachments (RFC 2046 §5.1.3). It holds `=_`,
 * which neither base64 nor the quoted-printable encoding holds, and no boundary of a message is
 * the beginning of another (the alternatives', {@link RELATED_BOUNDARY} and this), so no part holds
 * any of them.
 */
export const MIXED_BOUNDARY = '=_mixed';
/**
 * The boundary between a message's HTML and the inline parts it shows (RFC 2387 §3), held to the
 * same rules as {@link MIXED_BOUNDARY}.
 */
export const RELATED_BOUNDARY = '=_related';

/** The bytes of one line of base64: four characters for each three bytes. */
const LINE_BYTES = (MOST_BASE64_LINE / 4) * 3;
/** What starts a name in RFC 2231's extended form: its charset and an empty language. */
const EXTENDED = "UTF-8''";
/**
 * The characters a `cid:` URL holds as themselves besides letters and digits: RFC 3986's
 * unreserved ones and the `@`. Every other byte of a content id is written `%XX` (RFC 2392 §2), so
 * no URL is cut short by a `#` or a `?`, and none closes the HTML attribute it stands in.
 */
const URL_CHARACTERS = /^[A-Za-z0-9._~@-]$/;
/** A type and a subtype, each a restricted name of RFC 6838 §4.2. */
const TYPED = /^[A-Za-z0-9][A-Za-z0-9!#$&^_.+-]{0,126}\/[A-Za-z0-9][A-Za-z0-9!#$&^_.+-]{0,126}$/;

/**
 * A file a message carries, written as a part of its own (RFC 2183): its media type, its name, and
 * its bytes in base64.
 *
 * An attachment is a part after the text that a reader offers to save. An inline part
 * ({@link Attachment.inline}) is one the HTML shows by its content id, as `<img src="cid:…">`
 * (RFC 2392), and stands beside the HTML in a `multipart/related` part (RFC 2387).
 *
 * Its name, its type and its content id are checked when it is made, so none of them ends a line,
 * closes a parameter or names a boundary: no attachment adds a field or a part.
 */
export class Attachment {
    /** The name it is saved by. */
    readonly filename: string;
    /** Its media type, in lower case. */
    readonly mediaType: string;
    /** Its bytes. */
    readonly content: Uint8Array;
    /** Its content id, without its angle brackets, where it is an inline part. */
    readonly contentId: string | undefined;

    private constructor(
        filename: string,
        mediaType: string,
        content: Uint8Array,
        contentId?: string,
    ) {
        this.filename = filename;
        this.mediaType = mediaType;
        this.content = content;
        this.contentId = contentId;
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
     * The same file as an inline part the HTML shows by `contentId`, such as `logo@example.org`,
     * with its angle brackets or without them: written `Content-Disposition: inline` with a
     * `Content-ID`, and shown where the HTML names {@link Attachment.url}.
     *
     * A content id is a message id (RFC 2045 §7, RFC 5322 §3.6.4), held to the form
     * `MessageId.of` takes: a dot-atom of ASCII, `@`, and a host name. One of letters, digits, dots
     * and hyphens alone is written in its URL as it is, which every reader matches. It throws a
     * `bad_content_id` {@link MailError} where `contentId` is no such id, or is longer than
     * `MOST_MESSAGE_ID` bytes.
     */
    inline(contentId: string): Attachment {
        const id = identified(contentId);
        if (id === undefined) {
            throw new MailError('bad_content_id');
        }
        return new Attachment(this.filename, this.mediaType, this.content, id);
    }

    /**
     * The `cid:` URL the HTML shows it by (RFC 2392), such as `cid:logo@example.org`, where it is an
     * inline part: its content id, each byte but a letter, a digit, `-._~` and `@` written `%XX`.
     */
    url(): string | undefined {
        if (this.contentId === undefined) {
            return undefined;
        }
        let url = 'cid:';
        for (const character of this.contentId) {
            url += URL_CHARACTERS.test(character)
                ? character
                : `%${hex(Number(character.codePointAt(0)))}`;
        }
        return url;
    }

    /**
     * The part it is written as: its `Content-Type` naming it as RFC 2047 writes a name, for the
     * readers that read a name nowhere else, its `Content-Disposition` (`attachment`, or `inline`
     * for an inline part) naming it as RFC 2231 writes one, an inline part's `Content-ID`, its
     * `Content-Transfer-Encoding`, a blank line, and its bytes in base64 in lines of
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
        head.token(this.contentId === undefined ? 'attachment;' : 'inline;');
        const disposed = `filename="${this.filename}"`;
        if (plain(this.filename) && disposed.length < MOST_HEADER_LINE) {
            head.token(disposed);
        } else {
            for (const segment of extended(this.filename)) {
                head.token(segment);
            }
        }
        head.end();
        if (this.contentId !== undefined) {
            // An id of at most `MOST_MESSAGE_ID` bytes fills one line after its field's name, so it
            // is never folded.
            head.start('Content-ID');
            head.token(`<${this.contentId}>`);
            head.end();
        }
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
        const text = String.fromCodePoint(byte);
        written += /^[A-Za-z0-9!#$&+.^_`|~-]$/.test(text) ? text : `%${hex(byte)}`;
    }
    return written;
}
