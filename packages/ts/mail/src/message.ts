// A message, written as RFC 5322 and RFC 2045 to 2047 say, and the envelope it is sent in.

import { lower } from '@nightworksio/lunarlight-bytes';

import type { Address, Mailbox, MessageId } from './address.ts';
import { type Attachment, MIXED_BOUNDARY, RELATED_BOUNDARY } from './attachment.ts';
import { bytesOf, wellFormed } from './characters.ts';
import { MOST_ATTACHMENTS, MOST_RECIPIENTS, MailError } from './error.ts';
import { Head, named } from './head.ts';
import { date, oneLine, quotedPrintable } from './mail.ts';

/**
 * The boundary between a message's alternatives (RFC 2046 §5.1.1). It holds `=_`, which no
 * quoted-printable body holds (RFC 2045 §6.7), so no body holds the boundary, whatever it says.
 */
export const BOUNDARY = '=_alternative';

/**
 * The fields a message writes itself from its own parts, which {@link Message.field} refuses so
 * that each stands once. A field whose name starts with `Content-` is refused too: a part's fields
 * are the writer's.
 */
const RESERVED: ReadonlySet<string> = new Set([
    'bcc',
    'cc',
    'date',
    'from',
    'in-reply-to',
    'mime-version',
    'message-id',
    'references',
    'reply-to',
    'sender',
    'subject',
    'to',
]);

/** One of a message's lists of recipients, by the name a vector writes it with. */
export type List = 'to' | 'cc' | 'bcc';

/** A recipient by its place in a message's lists, such as `cc[1]`; never by its address. */
export interface Position {
    readonly list: List;
    readonly at: number;
}

/** Whom a message goes to: `to` and `cc` written in its header, `bcc` in its envelope alone. */
export class Recipients {
    /** Those written in the `To` field. */
    readonly to: readonly Mailbox[];
    /** Those written in the `Cc` field. */
    readonly cc: readonly Mailbox[];
    /** Those the message goes to unnamed in it. */
    readonly bcc: readonly Mailbox[];

    private constructor(to: readonly Mailbox[], cc: readonly Mailbox[], bcc: readonly Mailbox[]) {
        this.to = Object.freeze([...to]);
        this.cc = Object.freeze([...cc]);
        this.bcc = Object.freeze([...bcc]);
    }

    /**
     * The recipients in `to`, `cc` and `bcc`. It throws a {@link MailError}: `no_recipient` where
     * they name none, `too_many_recipients` where they name more than {@link MOST_RECIPIENTS}, and
     * `repeated_recipient` where they name one address twice, in any case of its domain.
     */
    static of(
        to: readonly Mailbox[],
        cc: readonly Mailbox[] = [],
        bcc: readonly Mailbox[] = [],
    ): Recipients {
        const recipients = new Recipients(to, cc, bcc);
        counted(recipients.envelope());
        return recipients;
    }

    /** Each recipient, `to`, then `cc`, then `bcc`, with its place. */
    positioned(): [Position, Mailbox][] {
        const lists: [List, readonly Mailbox[]][] = [
            ['to', this.to],
            ['cc', this.cc],
            ['bcc', this.bcc],
        ];
        return lists.flatMap(([list, mailboxes]) =>
            mailboxes.map((mailbox, at): [Position, Mailbox] => [{ list, at }, mailbox]),
        );
    }

    /** The place of the recipient at `index` of the envelope, which an error's `recipient` names. */
    position(index: number): Position | undefined {
        return this.positioned()[index]?.[0];
    }

    /** Every address the message goes to: `to`, then `cc`, then `bcc`. */
    envelope(): Address[] {
        return [...this.to, ...this.cc, ...this.bcc].map((mailbox) => mailbox.address);
    }
}

/** Whether `addresses` are recipients one message goes to: at least one, at most {@link MOST_RECIPIENTS}, each once. */
function counted(addresses: readonly Address[]): void {
    if (addresses.length === 0) {
        throw new MailError('no_recipient');
    }
    if (addresses.length > MOST_RECIPIENTS) {
        throw new MailError('too_many_recipients');
    }
    addresses.forEach((address, at) => {
        if (addresses.slice(at + 1).some((other) => address.same(other))) {
            throw new MailError('repeated_recipient');
        }
    });
}

/** Whom a message is sent from and to, as SMTP's `MAIL FROM` and `RCPT TO` say it, apart from what its header says. */
export class Envelope {
    /** The address it is sent from. */
    readonly from: Address;
    /** Every address it goes to. */
    readonly to: readonly Address[];

    private constructor(from: Address, to: readonly Address[]) {
        this.from = from;
        this.to = Object.freeze([...to]);
    }

    /** A message sent from `from` to each of `to`, in its order. It throws as {@link Recipients.of} says of `to`. */
    static of(from: Address, to: readonly Address[]): Envelope {
        counted(to);
        return new Envelope(from, to);
    }

    /** Whether an address of it is beyond ASCII, which only a server that offers SMTPUTF8 takes. */
    get needsUtf8(): boolean {
        return !this.from.isAscii || this.to.some((to) => !to.isAscii);
    }
}

/** A message as written, and the envelope it is sent in. */
export interface Written {
    /** The message. */
    readonly text: string;
    /** Its envelope: its sender's address, and every recipient's, `bcc` among them. */
    readonly envelope: Envelope;
}

/**
 * A message as {@link Message.written} gives it, whose JSON and what Node's inspector prints say how
 * long it is and its envelope, and not what it says: a message holds a sign-in link or a code as
 * often as anything.
 */
class WrittenMessage implements Written {
    readonly text: string;
    readonly envelope: Envelope;

    constructor(text: string, envelope: Envelope) {
        this.text = text;
        this.envelope = envelope;
    }

    /** How long the message is, in bytes of UTF-8, and its envelope. */
    toJSON(): { readonly bytes: number; readonly envelope: Envelope } {
        return { bytes: bytesOf(this.text), envelope: this.envelope };
    }
}

Object.defineProperty(WrittenMessage.prototype, Symbol.for('nodejs.util.inspect.custom'), {
    value(
        this: WrittenMessage,
        _depth: number,
        options: object,
        inspect: (value: unknown, options: object) => string,
    ): string {
        return `Written ${inspect(this.toJSON(), options)}`;
    },
});

/** What a message is made of. */
export interface Parts {
    readonly from: Mailbox;
    readonly replyTo?: Mailbox;
    readonly recipients: Recipients;
    readonly subject: string;
    readonly text: string;
    readonly html?: string;
    readonly id: MessageId;
    readonly inReplyTo?: MessageId;
    readonly references: readonly MessageId[];
    readonly date: Date;
    readonly blind: boolean;
    readonly fields: readonly (readonly [string, string])[];
    readonly attachments: readonly Attachment[];
}

/**
 * What `message` is made of, for the requests of a provider's API, each of which writes the parts
 * as that provider takes them. It is set by {@link Message} itself, and is no part of the package's
 * entry.
 */
export let partsOf: (message: Message) => Parts;

/**
 * A message to write: who sends it, whom it goes to, what it says and how it threads.
 *
 * Each field it writes stands once: its own from its parts, and those a caller adds with
 * {@link Message.field}. Every address and name is a {@link Mailbox}, read and checked, and every
 * text of a field is written so that it ends no line: no text it is handed adds a field, a
 * recipient or a part. Each method answers a new message and leaves this one as it was.
 */
export class Message {
    readonly #parts: Parts;

    static {
        partsOf = (message: Message): Parts => message.#parts;
    }

    private constructor(parts: Parts) {
        this.#parts = parts;
    }

    /** A message from `from` to `recipients`, known by `id` and dated `date`, with no subject and an empty plain-text body. */
    static of(from: Mailbox, recipients: Recipients, id: MessageId, date: Date): Message {
        return new Message({
            from,
            recipients,
            subject: '',
            text: '',
            id,
            references: [],
            date: new Date(date),
            blind: false,
            fields: [],
            attachments: [],
        });
    }

    /** The same message, its replies going to `mailbox` rather than to its sender. */
    replyTo(mailbox: Mailbox): Message {
        return new Message({ ...this.#parts, replyTo: mailbox });
    }

    /** The same message, its subject `subject` made {@link oneLine}: a subject is one line of a list of messages. */
    subject(subject: string): Message {
        return new Message({ ...this.#parts, subject: oneLine(subject) });
    }

    /** The same message, its plain-text body `text`. */
    text(text: string): Message {
        return new Message({ ...this.#parts, text: wellFormed(text) });
    }

    /** The same message, with `html` as the alternative to its plain text (RFC 2046 §5.1.4), written after it as the one a reader prefers. */
    html(html: string): Message {
        return new Message({ ...this.#parts, html: wellFormed(html) });
    }

    /**
     * The same message, replying to `parent`, whose own `References` were `earlier`
     * (RFC 5322 §3.6.4): it is written `In-Reply-To` `parent`, and its `References` are `earlier`
     * then `parent`.
     */
    inReplyTo(parent: MessageId, earlier: readonly MessageId[] = []): Message {
        return new Message({ ...this.#parts, inReplyTo: parent, references: [...earlier] });
    }

    /**
     * The same message, its `bcc` written in a `Bcc` field, for a transport that reads a message's
     * recipients from its fields alone. Otherwise a blind copy stands in the envelope alone.
     */
    bccWritten(): Message {
        return new Message({ ...this.#parts, blind: true });
    }

    /**
     * The same message, with the field `name` holding `value` made {@link oneLine}, written after
     * its own fields as unstructured text, such as `Auto-Submitted: auto-generated` (RFC 3834 §5)
     * or a `List-Unsubscribe`. It throws a `bad_field_name` {@link MailError} where `name` is not a
     * field's name, and `reserved_field` where it is one the message writes itself, or one added
     * already, in any case.
     */
    field(name: string, value: string): Message {
        if (!named(name)) {
            throw new MailError('bad_field_name');
        }
        const lowered = lower(name);
        if (
            RESERVED.has(lowered) ||
            lowered.startsWith('content-') ||
            this.#parts.fields.some(([added]) => lower(added) === lowered)
        ) {
            throw new MailError('reserved_field');
        }
        return new Message({
            ...this.#parts,
            fields: [...this.#parts.fields, [name, oneLine(value)]],
        });
    }

    /**
     * The same message, carrying `attachment` after its text and the attachments it carries
     * already (RFC 2046 §5.1.3), or, where it is an inline part ({@link Attachment.inline}), after
     * its HTML and the inline parts it carries already (RFC 2387). It throws a
     * `too_many_attachments` {@link MailError} where it carries {@link MOST_ATTACHMENTS} already,
     * inline parts among them, and `repeated_content_id` where `attachment` is an inline part of a
     * content id one it carries has, in any case, as no reader could tell which of the two the HTML
     * shows.
     */
    attach(attachment: Attachment): Message {
        if (this.#parts.attachments.length >= MOST_ATTACHMENTS) {
            throw new MailError('too_many_attachments');
        }
        const id = attachment.contentId;
        // RFC 5322 holds an id's left part to its case, but a reader that finds a `cid:` URL's part
        // may not, and an id is ASCII, so no two ids a reader could mix up stand in one message.
        if (
            id !== undefined &&
            this.#parts.attachments.some(
                (carried) =>
                    carried.contentId !== undefined && lower(carried.contentId) === lower(id),
            )
        ) {
            throw new MailError('repeated_content_id');
        }
        return new Message({
            ...this.#parts,
            attachments: [...this.#parts.attachments, attachment],
        });
    }

    /**
     * The message as it is sent, at most `most` bytes, and its envelope: CRLF lines of printable
     * ASCII, a space or a tab, none longer than 998 bytes; an address beyond ASCII is written in
     * UTF-8 (RFC 6532), which only a server that offers SMTPUTF8 takes.
     *
     * Its body is the one each part is read in by every reader, as the mail clients that write
     * HTML with images write it:
     *
     * ```text
     * multipart/mixed                  where it carries attachments
     *   multipart/alternative          where it has HTML
     *     text/plain
     *     multipart/related            where it carries inline parts
     *       text/html                  the root, which shows them
     *       each inline part
     *   each attachment
     * ```
     *
     * The inline parts stand beside the HTML alone: a reader that shows the plain text lists none
     * of them, and one that shows the HTML finds each by its content id in the part the HTML
     * stands in (RFC 2387 §3: the root is the first part, of the type the `type` parameter names).
     *
     * It throws an `inline_without_html` {@link MailError} where it carries an inline part and has
     * no HTML to show it, and `too_large` where the message would be longer than `most` bytes.
     */
    written(most: number): Written {
        const parts = this.#parts;
        const inline = parts.attachments.filter((part) => part.contentId !== undefined);
        const attached = parts.attachments.filter((part) => part.contentId === undefined);
        if (parts.html === undefined && inline.length > 0) {
            throw new MailError('inline_without_html');
        }
        const head = new Head();
        head.start('Date');
        head.token(date(parts.date));
        head.end();
        head.start('From');
        head.mailbox(parts.from, true);
        head.end();
        if (parts.replyTo !== undefined) {
            head.start('Reply-To');
            head.mailbox(parts.replyTo, true);
            head.end();
        }
        head.listed('To', parts.recipients.to);
        head.listed('Cc', parts.recipients.cc);
        if (parts.blind) {
            head.listed('Bcc', parts.recipients.bcc);
        }
        if (parts.subject !== '') {
            head.start('Subject');
            head.unstructured(parts.subject);
            head.end();
        }
        head.start('Message-ID');
        head.token(parts.id.toString());
        head.end();
        if (parts.inReplyTo !== undefined) {
            head.start('In-Reply-To');
            head.token(parts.inReplyTo.toString());
            head.end();
            head.start('References');
            for (const earlier of [...parts.references, parts.inReplyTo]) {
                head.token(earlier.toString());
            }
            head.end();
        }
        for (const [name, value] of parts.fields) {
            head.start(name);
            head.unstructured(value);
            head.end();
        }
        head.start('MIME-Version');
        head.token('1.0');
        head.end();
        let message = head.text;
        let body = this.#body(inline);
        if (attached.length > 0) {
            body = multipart('multipart/mixed', MIXED_BOUNDARY, [
                body,
                ...attached.map((part) => [part]),
            ]);
        }
        // The length is worked out first, so a message over its bound is refused before its
        // attachments are written in base64. Every piece of the body is ASCII.
        const length = body.reduce((length, piece) => length + piece.length, bytesOf(message));
        if (length > most) {
            throw new MailError('too_large', { sizes: [length, most] });
        }
        for (const piece of body) {
            message += typeof piece === 'string' ? piece : piece.part();
        }
        return new WrittenMessage(
            message,
            Envelope.of(parts.from.address, parts.recipients.envelope()),
        );
    }

    /**
     * The message's text as a part: its plain text alone, or the plain text and the HTML as
     * alternatives, the HTML beside the `inline` parts it shows where there are any.
     */
    #body(inline: readonly Attachment[]): Piece[] {
        const { text, html } = this.#parts;
        const plain = part('text/plain', text);
        if (html === undefined) {
            return [plain];
        }
        let shown: Piece[] = [part('text/html', html)];
        if (inline.length > 0) {
            shown = multipart('multipart/related; type="text/html"', RELATED_BOUNDARY, [
                shown,
                ...inline.map((part) => [part]),
            ]);
        }
        return multipart('multipart/alternative', BOUNDARY, [[plain], shown]);
    }
}

/**
 * A stretch of a message's body: text as it is written, or an attachment, whose length is known
 * before its base64 is written.
 */
type Piece = string | Attachment;

/**
 * `parts` as one multipart entity of `media` (RFC 2046 §5.1.1): its `Content-Type` naming
 * `boundary`, a blank line, each part after its delimiter and followed by the CRLF the next
 * delimiter starts with, and the close delimiter.
 */
function multipart(media: string, boundary: string, parts: readonly Piece[][]): Piece[] {
    const pieces: Piece[] = [`Content-Type: ${media}; boundary="${boundary}"\r\n\r\n`];
    for (const part of parts) {
        pieces.push(`--${boundary}\r\n`, ...part, '\r\n');
    }
    pieces.push(`--${boundary}--\r\n`);
    return pieces;
}

/** A body part's fields and its body in the quoted-printable encoding. */
function part(media: string, body: string): string {
    return `Content-Type: ${media}; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n${quotedPrintable(body)}`;
}
