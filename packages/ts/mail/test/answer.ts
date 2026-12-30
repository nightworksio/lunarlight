// What this package answers for a vector of `vectors/mail/`, whose shapes are written at the head
// of `crates/lunarlight-mail/tests/vectors.rs`. The kind of a case is its first directory, or its
// first two below `vendors/` and three below `vendors/message-id/`, which `cases.ts` hands over as
// `kind`.

import { utf8 } from '@nightworksio/lunarlight-shared';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import { Secret } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import {
    vendorAnswer,
    vendorMessageIdAnswer,
    vendorMessageIdRequest,
    vendorRequest,
    vendorTurn,
} from './vendors.ts';

// What a provider's refusal names beside its kind, which `tools/workerd.ts` reads from here too.
export { places } from './vendors.ts';
import {
    Address,
    Attachment,
    Auth,
    Dialogue,
    Envelope,
    MailError,
    Mailbox,
    Message,
    MessageId,
    type Opening,
    Recipients,
    Replies,
    type Step,
    addressField,
    date,
    isHostName,
    quotedPrintable,
    stuffed,
    unstructuredField,
} from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'address':
            return address(rest);
        case 'host': {
            const { text: written } = fields(rest, ['text']);
            return isHostName(text(written));
        }
        case 'mailbox':
            return mailbox(rest);
        case 'message-id': {
            const { text: written } = fields(rest, ['text']);
            return { id: MessageId.parse(text(written)).toString() };
        }
        case 'header':
            return header(rest);
        case 'body': {
            const { text: written } = fields(rest, ['text']);
            return { encoded: quotedPrintable(text(written)) };
        }
        case 'date': {
            const { time } = fields(rest, ['time']);
            return { date: date(new Date(text(time))) };
        }
        case 'message':
            return message(rest);
        case 'attachment': {
            const read = attachment(rest);
            const url = read.url();
            return url === undefined ? { part: read.part() } : { part: read.part(), url };
        }
        case 'stuffing': {
            const { message: written } = fields(rest, ['message']);
            return { data: stuffed(text(written)) };
        }
        case 'reply':
            return reply(rest);
        case 'dialogue':
            return dialogue(rest);
        case 'vendors/request':
            return vendorRequest(rest);
        case 'vendors/answer':
            return vendorAnswer(rest);
        case 'vendors/turn':
            return vendorTurn(rest);
        case 'vendors/message-id/request':
            return vendorMessageIdRequest(rest);
        case 'vendors/message-id/answer':
            return vendorMessageIdAnswer(rest);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

function address(input: Fields): unknown {
    const { text: written, utf8: wide } = fields(input, ['text', 'utf8']);
    const read = wide === true ? Address.parseUtf8(text(written)) : Address.parse(text(written));
    return { local: read.local, domain: read.domain, ascii: read.isAscii };
}

function mailbox(input: Fields): unknown {
    const { text: written, utf8: wide } = fields(input, ['text', 'utf8']);
    const read = wide === true ? Mailbox.parseUtf8(text(written)) : Mailbox.parse(text(written));
    return { name: read.name ?? null, address: read.address.toString(), written: read.written() };
}

function mailboxes(value: unknown): Mailbox[] {
    return list(value).map((written) => Mailbox.parseUtf8(text(written)));
}

function header(input: Fields): unknown {
    const { name, text: written, mailboxes: listed } = fields(input, ['name', 'text', 'mailboxes']);
    return {
        field:
            written === undefined
                ? addressField(text(name), mailboxes(listed))
                : unstructuredField(text(name), text(written)),
    };
}

function attachment(input: unknown): Attachment {
    const { filename, type, content_base64, content_id } = fields(input, [
        'filename',
        'type',
        'content_base64',
        'content_id',
    ]);
    const content = fromBase64(text(content_base64));
    if (content === undefined) {
        throw new TypeError('the content is no base64');
    }
    const read = Attachment.of(text(filename), text(type), content);
    return content_id === undefined ? read : read.inline(text(content_id));
}

function message(input: Fields): unknown {
    const { most, ...rest } = input;
    const sent = letter(rest).written(typeof most === 'number' ? most : Number.MAX_SAFE_INTEGER);
    return {
        message: sent.text,
        sender: sent.envelope.from.toString(),
        recipients: sent.envelope.to.map(String),
    };
}

/** The message a `message/` case's input describes, not yet written. */
export function letter(input: Fields): Message {
    const given = fields(input, [
        'from',
        'to',
        'cc',
        'bcc',
        'reply_to',
        'subject',
        'text',
        'html',
        'id',
        'date',
        'in_reply_to',
        'references',
        'fields',
        'bcc_written',
        'attachments',
    ]);
    const recipients = Recipients.of(
        mailboxes(given['to']),
        mailboxes(given['cc']),
        mailboxes(given['bcc']),
    );
    let written = Message.of(
        Mailbox.parseUtf8(text(given['from'])),
        recipients,
        MessageId.parse(text(given['id'])),
        new Date(text(given['date'])),
    );
    const replyTo = optional(given['reply_to']);
    if (replyTo !== undefined) {
        written = written.replyTo(Mailbox.parseUtf8(replyTo));
    }
    const subject = optional(given['subject']);
    if (subject !== undefined) {
        written = written.subject(subject);
    }
    const body = optional(given['text']);
    if (body !== undefined) {
        written = written.text(body);
    }
    const html = optional(given['html']);
    if (html !== undefined) {
        written = written.html(html);
    }
    const parent = optional(given['in_reply_to']);
    if (parent !== undefined) {
        const earlier = list(given['references']).map((id) => MessageId.parse(text(id)));
        written = written.inReplyTo(MessageId.parse(parent), earlier);
    }
    for (const field of list(given['fields'])) {
        const [name, value] = list(field);
        written = written.field(text(name), text(value));
    }
    if (given['bcc_written'] === true) {
        written = written.bccWritten();
    }
    for (const attached of list(given['attachments'])) {
        written = written.attach(attachment(attached));
    }
    return written;
}

function reply(input: Fields): unknown {
    const { received } = fields(input, ['received']);
    const replies = new Replies();
    const read: unknown[] = [];
    for (const piece of list(received)) {
        replies.take(utf8(text(piece)));
        for (let one = replies.reply(); one !== undefined; one = replies.reply()) {
            read.push({ code: one.code, enhanced: one.enhanced ?? null, lines: one.lines });
        }
    }
    return { replies: read, pending: replies.pending };
}

function opening(name: unknown): Opening {
    const named = text(name);
    if (named === 'tls' || named === 'starttls' || named === 'plain') {
        return named;
    }
    throw new TypeError(`no opening ${named}`);
}

function signedIn(credentials: unknown): Auth {
    const { mechanism, username, password } = fields(credentials, [
        'mechanism',
        'username',
        'password',
    ]);
    const secret = Secret.named('PASSWORD', text(password));
    switch (text(mechanism)) {
        case 'plain':
            return Auth.plain(text(username), secret);
        case 'login':
            return Auth.login(text(username), secret);
        case 'xoauth2':
            return Auth.xoauth2(text(username), secret);
        default:
            throw new TypeError(`no mechanism ${text(mechanism)}`);
    }
}

function dialogue(input: Fields): unknown {
    const given = fields(input, [
        'hello',
        'opening',
        'server',
        'auth',
        'cleartext',
        'envelope',
        'message',
    ]);
    const opened = opening(given['opening']);
    let session: Dialogue;
    if (given['envelope'] === undefined) {
        session = Dialogue.probing(text(given['hello']), opened);
    } else {
        const { from, to } = fields(given['envelope'], ['from', 'to']);
        const envelope = Envelope.of(
            Address.parseUtf8(text(from)),
            list(to).map((one) => Address.parseUtf8(text(one))),
        );
        session = Dialogue.sending(text(given['hello']), opened, envelope, text(given['message']));
    }
    if (given['auth'] !== undefined) {
        session.signingIn(signedIn(given['auth']));
    }
    if (given['cleartext'] === true) {
        session.cleartextAllowed();
    }
    const said: string[] = [];
    for (const piece of list(given['server'])) {
        let step: Step;
        try {
            step = session.receive(utf8(text(piece)));
        } catch (error) {
            if (error instanceof MailError) {
                return ended(said, 'closed', error);
            }
            throw error;
        }
        while (step.next !== 'receive') {
            if (step.next === 'send') {
                said.push(step.line.expose());
                break;
            }
            if (step.next === 'quit') {
                return ended(said, 'quit', step.outcome);
            }
            said.push('[tls]');
            step = session.secured();
        }
    }
    throw new Error('the server closed the connection before the session ended');
}

function ended(
    said: readonly string[],
    how: string,
    outcome: { code: number } | MailError,
): unknown {
    const error = outcome instanceof MailError ? outcome : undefined;
    return {
        said,
        ended: how,
        last: outcome instanceof MailError ? null : outcome.code,
        error: error?.kind ?? null,
        stage: error?.context.stage ?? null,
        code: error?.context.code ?? null,
        enhanced: error?.context.enhanced ?? null,
        recipient: error?.context.recipient ?? null,
    };
}
