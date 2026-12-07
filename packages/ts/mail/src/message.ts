// A message, written as RFC 5322 and RFC 2045 to 2047 say, and the envelope it is sent in.

import type { Address, Mailbox, MessageId } from './address.ts';
import { type Attachment, MIXED_BOUNDARY } from './attachment.ts';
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
const RESERVED = [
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
];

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

/** What a message is made of. */
interface Parts {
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
 * A message to write: who sends it, whom it goes to, what it says and how it threads.
 *
 * Each field it writes stands once: its own from its parts, and those a caller adds with
 * {@link Message.field}. Every address and name is a {@link Mailbox}, read and checked, and every
 * text of a field is written so that it ends no line: no text it is handed adds a field, a
 * recipient or a part. Each method answers a new message and leaves this one as it was.
 */
export class Message {
    readonly #parts: Parts;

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
            date: new Date(date.getTime()),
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
            RESERVED.includes(lowered) ||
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
     * already (RFC 2046 §5.1.3). It throws a `too_many_attachments` {@link MailError} where it
     * carries {@link MOST_ATTACHMENTS} already.
     */
    attach(attachment: Attachment): Message {
        if (this.#parts.attachments.length >= MOST_ATTACHMENTS) {
            throw new MailError('too_many_attachments');
        }
        return new Message({
            ...this.#parts,
            attachments: [...this.#parts.attachments, attachment],
        });
    }

    /**
     * The message as it is sent, at most `most` bytes, and its envelope: CRLF lines of printable
     * ASCII, a space or a tab, none longer than 998 bytes; an address beyond ASCII is written in
     * UTF-8 (RFC 6532), which only a server that offers SMTPUTF8 takes. It throws a `too_large`
     * {@link MailError} where the message would be longer than `most` bytes.
     */
    written(most: number): Written {
        const parts = this.#parts;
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
        const body = this.#body();
        if (parts.attachments.length === 0) {
            message += body;
            const length = bytesOf(message);
            if (length > most) {
                throw new MailError('too_large', { sizes: [length, most] });
            }
        } else {
            message += `Content-Type: multipart/mixed; boundary="${MIXED_BOUNDARY}"\r\n\r\n`;
            const delimiter = `--${MIXED_BOUNDARY}\r\n`;
            const close = `--${MIXED_BOUNDARY}--\r\n`;
            // Each part is followed by the CRLF its delimiter starts with, and the length is worked
            // out first, so a message over its bound is refused before its attachments are written
            // in base64.
            const length = parts.attachments.reduce(
                (length, attachment) => length + delimiter.length + attachment.length + 2,
                bytesOf(message) + close.length + delimiter.length + body.length + 2,
            );
            if (length > most) {
                throw new MailError('too_large', { sizes: [length, most] });
            }
            message += delimiter + body;
            for (const attachment of parts.attachments) {
                message += `\r\n${delimiter}${attachment.part()}`;
            }
            message += `\r\n${close}`;
        }
        return {
            text: message,
            envelope: Envelope.of(parts.from.address, parts.recipients.envelope()),
        };
    }

    /** The message's text as a part: its plain text alone, or the plain text and the HTML as alternatives. */
    #body(): string {
        const { text, html } = this.#parts;
        if (html === undefined) {
            return part('text/plain', text);
        }
        let body = `Content-Type: multipart/alternative; boundary="${BOUNDARY}"\r\n\r\n`;
        for (const [media, written] of [
            ['text/plain', text],
            ['text/html', html],
        ] as const) {
            body += `--${BOUNDARY}\r\n${part(media, written)}\r\n`;
        }
        return `${body}--${BOUNDARY}--\r\n`;
    }
}

/** A body part's fields and its body in the quoted-printable encoding. */
function part(media: string, body: string): string {
    return `Content-Type: ${media}; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n${quotedPrintable(body)}`;
}

/** `text` with each ASCII capital as its small letter. */
function lower(text: string): string {
    return text.replace(/[A-Z]/g, (capital) => capital.toLowerCase());
}
