import { inspect } from 'node:util';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { ATEXT } from '@nightworksio/lunarlight-ident';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import * as mail from '../src/index.ts';
import {
    Address,
    Attachment,
    Auth,
    Dialogue,
    Envelope,
    KINDS,
    MOST_DOMAIN,
    MOST_LABEL,
    MOST_RECIPIENTS,
    MOST_REPLY_LINE,
    MailError,
    Mailbox,
    Message,
    MessageId,
    Recipients,
    Replies,
    type Step,
    addressField,
    date,
    isHostName,
    oneLine,
    port,
    quotedPrintable,
    unstructuredField,
} from '../src/index.ts';

test('every kind has a sentence of its own', () => {
    const sentences = KINDS.map((kind) => new MailError(kind).message);
    expect(new Set(sentences).size).toBe(35);
    expect(KINDS.map((kind) => new MailError(kind).said.id)).toEqual(
        KINDS.map((kind) => `mail.kind.${kind}`),
    );
});

test('every bound, every word and every sentence is the Rust crate’s', () => {
    const { ATEXT: atext, KINDS: said, ...all } = tables('mail');
    // `VENDORS` is the `vendors` entry's, which vendors.test.ts holds to it.
    const constants = Object.fromEntries(
        Object.entries(all).filter(([name]) => name !== 'VENDORS'),
    );
    const exported: Readonly<Record<string, unknown>> = mail;
    expect(ATEXT).toBe(atext);
    expect(
        Object.fromEntries(Object.keys(constants).map((name) => [name, exported[name]])),
    ).toEqual(constants);
    expect(Object.fromEntries(KINDS.map((kind) => [kind, new MailError(kind).message]))).toEqual(
        said,
    );
    expect(Object.fromEntries(KINDS.map((kind) => [kind, mail.says(kind)]))).toEqual(said);
});

test('an error says its stage, its recipient, its codes and its sizes, and no words of the server', () => {
    const error = new MailError('refused', {
        stage: 'recipient',
        code: 550,
        enhanced: '5.1.1',
    }).with({
        recipient: 2,
    });
    expect(error.message).toBe(
        "the SMTP server refused in its answer to RCPT TO, for the envelope's recipient 2 counted from 0, so the message went to no one (550 5.1.1)",
    );
    expect(error.transient).toBe(false);
    expect(new MailError('transient', { code: 421 }).message).toBe(
        'the SMTP server asked to be tried again later (421)',
    );
    expect(new MailError('transient').transient).toBe(true);
    const kind = { id: 'mail.kind.refused', arguments: {} };
    const during = { id: 'mail.during.recipient', arguments: { fault: kind } };
    const { said } = new MailError('refused', { stage: 'recipient', recipient: 1, code: 550 });
    expect(JSON.parse(JSON.stringify(said))).toEqual({
        id: 'mail.more.code',
        arguments: {
            fault: { id: 'mail.more.recipient', arguments: { fault: during, at: 1 } },
            code: 550,
        },
    });
    expect(new MailError('too_large', { sizes: [10, 5] }).message).toBe(
        'the message is larger than it may be: it is 10 bytes, and may be 5',
    );
});

test('a host name is labels of letters, digits and hyphens within its bounds', () => {
    const label = 'd'.repeat(MOST_LABEL);
    // Labels of 63, 63, 63 and 61 bytes and three dots make 253 bytes: the most.
    const longest = [label, label, label, 'd'.repeat(61)].join('.');
    expect(longest).toHaveLength(MOST_DOMAIN);
    for (const host of [
        'smtp.example.org',
        'localhost',
        'Example.ORG',
        'a-1.b2',
        'xn--bcher-kva.example',
        '1.example',
        'a',
        label,
        longest,
    ]) {
        expect(isHostName(host), host).toBe(true);
    }
    for (const host of [
        '',
        '.',
        'example.org.',
        '.example.org',
        'a..b',
        '-a.example',
        'a-.example',
        'a_b.example',
        'bücher.example',
        '[192.0.2.1]',
        '192.0.2.1',
        'example.0x7f',
        '[IPv6:2001:db8::1]',
        '2001:db8::1',
        'a b.example',
        'example.org\n',
        'smtp.example.org:587',
        // Labels of 63, 63, 63, 60 and 1 bytes: one byte past the most, each label within its own.
        `${longest.slice(0, -1)}.a`,
        `${label}d.example`,
    ]) {
        expect(isHostName(host), JSON.stringify(host)).toBe(false);
    }
});

test('an opening has its port', () => {
    expect([port('tls'), port('starttls'), port('plain')]).toEqual([465, 587, 25]);
});

test('a recipient is named by its place', () => {
    const recipients = Recipients.of(
        [Mailbox.parse('a@example.org')],
        [Mailbox.parse('b@example.org'), Mailbox.parse('c@example.org')],
        [Mailbox.parse('d@example.org')],
    );
    expect(recipients.position(2)).toEqual({ list: 'cc', at: 1 });
    expect(recipients.position(3)).toEqual({ list: 'bcc', at: 0 });
    expect(recipients.position(4)).toBeUndefined();
    expect(
        Recipients.of([Mailbox.parse('a@example.org')])
            .envelope()
            .map(String),
    ).toEqual(['a@example.org']);
    expect(Address.parse('a@Example.ORG').same(Address.parse('a@example.org'))).toBe(true);
    expect(Address.parse('A@example.org').same(Address.parse('a@example.org'))).toBe(false);
});

test('an envelope beyond ASCII needs SMTPUTF8', () => {
    const ascii = Address.parse('a@example.org');
    const wide = Address.parseUtf8('jörg@example.org');
    expect(Envelope.of(ascii, [Address.parse('b@example.org')]).needsUtf8).toBe(false);
    expect(Envelope.of(wide, [ascii]).needsUtf8).toBe(true);
    expect(Envelope.of(ascii, [wide]).needsUtf8).toBe(true);
    expect(() => Envelope.of(ascii, [])).toThrow('names no recipient');
});

test('a reply that never ends its line is refused once it is too long', () => {
    const replies = new Replies();
    replies.take(utf8('2'.repeat(MOST_REPLY_LINE)));
    expect(replies.reply()).toBeUndefined();
    replies.take(utf8('5'));
    expect(() => replies.reply()).toThrow('longer than is read');
});

test('a date is written in UTC', () => {
    expect(date(new Date('2026-11-28T09:04:11+01:00'))).toBe('Sat, 28 Nov 2026 08:04:11 +0000');
});

test('a message is left as it was by what is made of it', () => {
    const message = Message.of(
        Mailbox.parse('a@example.org'),
        Recipients.of([Mailbox.parse('b@example.org')]),
        MessageId.of('x', 'example.org'),
        new Date('2026-11-28T08:04:11Z'),
    );
    const before = message.written(Infinity).text;
    message.subject('Changed').text('Changed').bccWritten();
    expect(message.written(Infinity).text).toBe(before);
});

test('a written message shows how long it is and never what it says', () => {
    const written = Message.of(
        Mailbox.parse('a@example.org'),
        Recipients.of([Mailbox.parse('b@example.org')]),
        MessageId.of('x', 'example.org'),
        new Date('2026-11-28T08:04:11Z'),
    )
        .subject('Your code is hunter1')
        .text('Sign in: https://example.org/in?token=hunter2')
        .written(Infinity);
    for (const shown of [
        JSON.stringify(written),
        inspect(written),
        inspect(written, { showHidden: true, depth: 9 }),
    ]) {
        expect(shown).not.toContain('hunter');
        expect(shown).not.toContain('token');
    }
    const bytes = new TextEncoder().encode(written.text).length;
    expect(JSON.stringify(written)).toBe(JSON.stringify({ bytes, envelope: written.envelope }));
    expect(inspect(written)).toMatch(
        new RegExp(`^Written \\{\\s+bytes: ${String(bytes)},\\s+envelope: Envelope \\{`),
    );
    expect(written.text).toContain('hunter2');
});

test('the length of an attachment is known before it is written', () => {
    for (const length of [0, 1, 2, 3, 56, 57, 58, 114, 1000]) {
        const attachment = Attachment.of(
            'a.bin',
            'application/octet-stream',
            new Uint8Array(length),
        );
        expect(attachment).toHaveLength(attachment.part().length);
        const inline = attachment.inline('a@example.org');
        expect(inline).toHaveLength(inline.part().length);
    }
});

test('an inline part leaves the file it was made from as it was', () => {
    const attachment = Attachment.of('logo.png', 'image/png', new Uint8Array([1]));
    const inline = attachment.inline('<logo@example.org>');
    expect(attachment.contentId).toBeUndefined();
    expect(attachment.url()).toBeUndefined();
    expect(inline.contentId).toBe('logo@example.org');
    expect(inline.url()).toBe('cid:logo@example.org');
    expect(inline.inline('other@example.org').contentId).toBe('other@example.org');
});

test('a message with inline parts is held to its bound before it is encoded', () => {
    const message = Message.of(
        Mailbox.parse('sender@example.org'),
        Recipients.of([Mailbox.parse('to@example.org')]),
        MessageId.of('x', 'example.org'),
        new Date('2026-11-28T08:04:11Z'),
    )
        .html('<p>Hi</p>')
        .attach(
            Attachment.of('big.png', 'image/png', new Uint8Array(10_000)).inline('big@example.org'),
        );
    const length = message.written(Infinity).text.length;
    expect(message.written(length).text).toHaveLength(length);
    expect(() => message.written(length - 1)).toThrow(MailError);
});

test('a sign-in written from a bound credential is bound to the credential’s hosts', () => {
    const password = Secret.named('PASSWORD', 'hunter2').onlyTo(['smtp.example']);
    for (const line of [
        Auth.plain('user', password).first(),
        Auth.xoauth2('user', password).first(),
        Auth.login('user', password).passwordLine(),
    ]) {
        expect(line.bound()?.hosts().map(String)).toEqual(['smtp.example']);
    }
    expect(Auth.login('user', Secret.of('hunter2')).passwordLine().bound()).toBeUndefined();
});

test('no sign-in shows its credential', () => {
    const password = Secret.named('PASSWORD', 'hunter2');
    for (const auth of [
        Auth.plain('user', password),
        Auth.login('user', password),
        Auth.xoauth2('user', password),
    ]) {
        const shown =
            JSON.stringify(auth) + String(auth.first()) + inspect(auth, { showHidden: true });
        expect(shown).not.toContain('hunter2');
        expect(shown).toContain('[REDACTED:PASSWORD]');
    }
    expect(inspect(Auth.plain('user', password))).toBe(
        "Auth {\n  mechanism: 'PLAIN',\n  username: 'user',\n  credential: [REDACTED:PASSWORD]\n}",
    );
    const unnamed = Auth.login('user', Secret.of('hunter2'));
    expect(String(unnamed.passwordLine())).toBe('[REDACTED]\r\n');
    expect(unnamed.passwordLine().expose()).toBe(`${btoa('hunter2')}\r\n`);
});

test('a dialogue refuses what it did not ask for', () => {
    const dialogue = Dialogue.probing('[192.0.2.1]', 'tls');
    expect(dialogue.signingIn(Auth.plain('u', Secret.of('p'))).cleartextAllowed()).toBe(dialogue);
    expect(dialogue.receive(utf8('220 '))).toEqual({ next: 'receive' });
    const hello = dialogue.receive(utf8('ready\r\n'));
    expect(hello.next === 'send' && hello.line.expose()).toBe('EHLO [192.0.2.1]\r\n');
    expect(() => dialogue.secured()).toThrow('did not ask for');
    const quit = dialogue.receive(utf8('554 no\r\n'));
    expect(
        quit.next === 'quit' && quit.outcome instanceof MailError && quit.outcome.context.stage,
    ).toBe('hello');
    expect(() => dialogue.receive(utf8('250 more\r\n'))).toThrow('did not ask for');
});

test('an unreadable reply ends the dialogue', () => {
    const dialogue = Dialogue.probing('client.example.org', 'tls');
    expect(() => dialogue.receive(utf8('hello\r\n'))).toThrow('no SMTP reply');
    expect(() => dialogue.receive(utf8('220 ready\r\n'))).toThrow('did not ask for');
});

test('a text that holds half a character is read as Rust reads it', () => {
    expect(quotedPrintable('a\uD800b')).toBe('a=EF=BF=BDb\r\n');
    expect(unstructuredField('Subject', 'a\uDC00')).toBe('Subject: =?UTF-8?Q?a=EF=BF=BD?=\r\n');
    expect(Mailbox.parse('a\uD800 <a@example.org>').name).toBe('a�');
});

/** Where `dialogue` stopped, after reading each reply of `replies` in turn. */
function after(dialogue: Dialogue, ...replies: string[]): Step {
    let step: Step = { next: 'receive' };
    for (const reply of replies) {
        step = dialogue.receive(utf8(reply));
    }
    return step;
}

/** The stage a step that ends the session in an error names. */
function stage(step: Step): string | undefined {
    return step.next === 'quit' && step.outcome instanceof MailError
        ? step.outcome.context.stage
        : undefined;
}

test('a refused STARTTLS ends the session at its stage', () => {
    const dialogue = Dialogue.probing('client.example.org', 'starttls');
    const asked = after(dialogue, '220 ready\r\n', '250-mx.example.org\r\n250 STARTTLS\r\n');
    expect(asked.next === 'send' && asked.line.expose()).toBe('STARTTLS\r\n');
    expect(stage(after(dialogue, '454 not now\r\n'))).toBe('starttls');
});

test('a LOGIN whose username is refused ends the session at the sign-in', () => {
    const dialogue = Dialogue.probing('client.example.org', 'tls').signingIn(
        Auth.login('user', Secret.of('hunter2')),
    );
    const named = after(
        dialogue,
        '220 ready\r\n',
        '250-mx.example.org\r\n250 AUTH LOGIN\r\n',
        '334 VXNlcm5hbWU6\r\n',
    );
    expect(named.next === 'send' && named.line.expose()).toBe(`${btoa('user')}\r\n`);
    expect(stage(after(dialogue, '535 no\r\n'))).toBe('auth');
});

test('a sign-in the mechanism cannot send is refused', () => {
    expect(() => Auth.login('', Secret.of('p'))).toThrow(MailError);
    expect(() => Auth.login('user', Secret.of(''))).toThrow(MailError);
    expect(() => Auth.xoauth2('us\x01er', Secret.of('token'))).toThrow(MailError);
    expect(() => Auth.xoauth2('user', Secret.of('to\x01ken'))).toThrow(MailError);
});

test('a field is named as a field is', () => {
    const mailbox = Mailbox.parse('a@example.org');
    expect(() => addressField('Bad Name', [mailbox])).toThrow(MailError);
    const message = Message.of(
        mailbox,
        Recipients.of([mailbox]),
        MessageId.of('x', 'example.org'),
        new Date('2026-11-28T08:04:11Z'),
    );
    expect(() => message.field('Bad Name', 'value')).toThrow(MailError);
});

test('a mailbox closed by an angle bracket it never opened has no address', () => {
    expect(() => Mailbox.parse('Name a@example.org>')).toThrow(
        expect.objectContaining({ kind: 'unaddressed' }),
    );
});

test('an address with nothing before its @ has a local part that is no dot-atom', () => {
    expect(() => Address.parse('@example.org')).toThrow(
        expect.objectContaining({ kind: 'bad_local' }),
    );
    expect(() => Mailbox.parse('  ')).toThrow(expect.objectContaining({ kind: 'empty' }));
    expect(Address.parse('a@example.org').same(Address.parse('a@example.net'))).toBe(false);
});

test('a name quoted on one side alone keeps its quote, which no name holds', () => {
    for (const text of ['"Name <a@example.org>', 'Name" <a@example.org>', '" <a@example.org>']) {
        expect(() => Mailbox.parse(text), text).toThrow(
            expect.objectContaining({ kind: 'bad_name' }),
        );
    }
    expect(Mailbox.parse('"Name" <a@example.org>').name).toBe('Name');
});

test('a content id is read inside its angle brackets, or whole without them', () => {
    const at = (id: string): string | undefined =>
        Attachment.of('a.png', 'image/png', new Uint8Array()).inline(id).contentId;
    expect(at('<a@example.org>')).toBe('a@example.org');
    expect(at('a@example.org')).toBe('a@example.org');
    for (const wrong of ['xa@example.org>', '<xa@example.org', '@example.org', '<@example.org>']) {
        expect(() => at(wrong), wrong).toThrow(expect.objectContaining({ kind: 'bad_content_id' }));
    }
});

test('a sign-in answered at once ends where its answer says', () => {
    for (const [answer, outcome] of [
        ['235 ok\r\n', 235],
        ['535 no\r\n', 'auth'],
    ] as const) {
        const dialogue = Dialogue.probing('client.example.org', 'tls').signingIn(
            Auth.xoauth2('user', Secret.of('token')),
        );
        const step = after(
            dialogue,
            '220 ready\r\n',
            '250-mx.example.org\r\n250 AUTH XOAUTH2\r\n',
            answer,
        );
        expect(
            step.next === 'quit' && !(step.outcome instanceof MailError) && step.outcome.code,
        ).toBe(typeof outcome === 'number' ? outcome : false);
        expect(stage(step)).toBe(typeof outcome === 'string' ? outcome : undefined);
    }
});

test('a name that reorders its text is refused', () => {
    expect(() => Attachment.of('a\u061Cb.txt', 'text/plain', new Uint8Array())).toThrow(MailError);
});

test('a name that hides a tag character is refused', () => {
    expect(() => Attachment.of('a\u{E0041}b.txt', 'text/plain', new Uint8Array())).toThrow(
        MailError,
    );
});

test('each character that hides or reorders text is refused, to each end of its range', () => {
    const name = (point: number): string => `a${String.fromCodePoint(point)}b.txt`;
    const hiding = [0xad, 0x61c, 0x180e, 0x200b, 0x200f, 0x202a, 0x202e, 0x2060, 0x206f, 0xfeff];
    for (const point of [...hiding, 0xfff9, 0xfffb, 0xe0000, 0xe007f]) {
        expect(() => Attachment.of(name(point), 'text/plain', new Uint8Array())).toThrow(
            expect.objectContaining({ kind: 'bad_filename' }),
        );
    }
    for (const point of [0xac, 0xae, 0x2010, 0x2070, 0xfff8, 0xfffc, 0xdffff, 0xe0080]) {
        expect(Attachment.of(name(point), 'text/plain', new Uint8Array()).filename).toBe(
            name(point),
        );
    }
});

test('an id that is no dot-atom at a host is refused', () => {
    expect(() => MessageId.of('a b', 'example.org')).toThrow(
        expect.objectContaining({ kind: 'bad_message_id' }),
    );
});

test('a keyword the server offers in small letters is offered', () => {
    const dialogue = Dialogue.probing('client.example.org', 'starttls');
    const asked = after(dialogue, '220 ready\r\n', '250-mx.example.org\r\n250 starttls\r\n');
    expect(asked.next === 'send' && asked.line.expose()).toBe('STARTTLS\r\n');
});

test('a dialogue that ended on more after STARTTLS is not secured, nor one secured once again', () => {
    const unasked = { kind: 'unasked' };
    const offered = '250-mx.example.org\r\n250 STARTTLS\r\n';
    const injected = Dialogue.probing('client.example.org', 'starttls');
    after(injected, '220 ready\r\n', offered);
    expect(() => injected.receive(utf8('220 go\r\n250 more\r\n'))).toThrow(
        expect.objectContaining({ kind: 'injected' }),
    );
    expect(() => injected.secured()).toThrow(expect.objectContaining(unasked));
    const asked = Dialogue.probing('client.example.org', 'starttls');
    expect(after(asked, '220 ready\r\n', offered, '220 go\r\n')).toEqual({ next: 'starttls' });
    expect(asked.secured().next).toBe('send');
    expect(() => asked.secured()).toThrow(expect.objectContaining(unasked));
});

describe('the size a server takes', () => {
    const from = Address.parse('a@example.org');
    const envelope = Envelope.of(from, [Address.parse('b@example.org')]);
    /** What the dialogue sending 11 bytes says once the server offers `lines`. */
    const offering = (...lines: string[]): Step => {
        const dialogue = Dialogue.sending('client.example.org', 'tls', envelope, 'hello world');
        const hello = ['mx.example.org', ...lines].map(
            (line, at) => `250${at === lines.length ? ' ' : '-'}${line}\r\n`,
        );
        return after(dialogue, '220 ready\r\n', hello.join(''));
    };
    const sent = (step: Step): string | false => step.next === 'send' && step.line.expose();

    test('is the word after SIZE, its sign and its zeros in front taken off', () => {
        expect(sent(offering('SIZE 100'))).toBe('MAIL FROM:<a@example.org> SIZE=11\r\n');
        expect(sent(offering('SIZE +0011 more'))).toBe('MAIL FROM:<a@example.org> SIZE=11\r\n');
        const step = offering('SIZE 0010');
        const refused = step.next === 'quit' && step.outcome instanceof MailError && step.outcome;
        expect(refused && [refused.kind, refused.context.sizes]).toEqual(['too_large', [11, 10]]);
    });

    test('is none where zero, no number or of another keyword', () => {
        for (const line of [
            'SIZE 0',
            'SIZE 00',
            'SIZE 10x',
            'SIZE',
            'SIZE  10',
            'XSIZE 10',
            'LIMIT 10',
        ]) {
            expect(sent(offering(line)), line).toBe('MAIL FROM:<a@example.org>\r\n');
        }
    });
});

test('a sign-in is refused by every answer its mechanism does not go on from', () => {
    const answered = (auth: Auth, ...replies: string[]): string | undefined =>
        stage(
            after(
                Dialogue.probing('client.example.org', 'tls').signingIn(auth),
                '220 ready\r\n',
                '250-mx.example.org\r\n250 AUTH PLAIN LOGIN XOAUTH2\r\n',
                ...replies,
            ),
        );
    const secret = Secret.of('secret');
    expect(answered(Auth.plain('user', secret), '334 \r\n')).toBe('auth');
    expect(answered(Auth.login('user', secret), '535 no\r\n')).toBe('auth');
    expect(answered(Auth.login('user', secret), '334 VXNlcm5hbWU6\r\n', '535 no\r\n')).toBe('auth');
});

test('a reply is read to the CR LF that ends each line, a CR or an LF alone held in it', () => {
    const replies = new Replies();
    replies.take(utf8('250-a\rb\nc\r\n'));
    expect(replies.reply()).toBeUndefined();
    // A line of a reply read, and the rest not yet sent.
    expect(replies.pending).toBe(true);
    replies.take(utf8('250 2.10.100 ok\r\n'));
    expect(replies.reply()).toEqual({
        code: 250,
        enhanced: undefined,
        lines: ['a\rb\nc', '2.10.100 ok'],
    });
    expect(replies.pending).toBe(false);
    const enhanced = new Replies();
    enhanced.take(utf8('550 5.100.100 no\r\n'));
    expect(enhanced.reply()?.enhanced).toBe('5.100.100');
    const empty = new Replies();
    empty.take(utf8('\r\n'));
    expect(() => empty.reply()).toThrow(expect.objectContaining({ kind: 'unreadable_reply' }));
});

test('a date names each day and month as RFC 5322 does, and a year in four digits', () => {
    const days = [0, 1, 2, 3, 4, 5, 6].map((day) => date(new Date(Date.UTC(2026, 0, 4 + day))));
    expect(days.map((written) => written.slice(0, 3))).toEqual([
        'Sun',
        'Mon',
        'Tue',
        'Wed',
        'Thu',
        'Fri',
        'Sat',
    ]);
    const months = Array.from({ length: 12 }, (_, month) => date(new Date(Date.UTC(2026, month))));
    expect(months.map((written) => written.slice(8, 11))).toEqual([
        'Jan',
        'Feb',
        'Mar',
        'Apr',
        'May',
        'Jun',
        'Jul',
        'Aug',
        'Sep',
        'Oct',
        'Nov',
        'Dec',
    ]);
    const early = new Date(Date.UTC(2000, 0, 1));
    early.setUTCFullYear(999);
    expect(date(early)).toBe('Tue, 01 Jan 0999 00:00:00 +0000');
});

test('one line holds no control character and one space between its words', () => {
    expect(oneLine(' a\u0007b \t\r\n c ')).toBe('ab c');
});

test('a control character other than a tab is encoded', () => {
    expect(quotedPrintable('a\u0001b\u001fc')).toBe('a=01b=1Fc\r\n');
});

test('unstructured text of an empty word is encoded, as it would read as one space', () => {
    expect(unstructuredField('Subject', 'a  b')).toContain('=?');
    expect(unstructuredField('Subject', 'a b')).toBe('Subject: a b\r\n');
});

test('a filename beyond ASCII keeps each attr-char as it is', () => {
    const part = Attachment.of('é!#$&+^`|.txt', 'text/plain', new Uint8Array()).part();
    expect(part).toContain('%C3%A9!#$&+^`|.txt');
});

test('each field a message writes itself is refused, in any case, as is one added twice', () => {
    const message = Message.of(
        Mailbox.parse('a@example.org'),
        Recipients.of([Mailbox.parse('b@example.org')]),
        MessageId.of('x', 'example.org'),
        new Date('2026-11-28T08:04:11Z'),
    );
    const reserved = ['bcc', 'cc', 'date', 'from', 'in-reply-to', 'mime-version', 'message-id'];
    for (const name of [...reserved, 'references', 'reply-to', 'sender', 'subject', 'to']) {
        for (const written of [name, name.toUpperCase()]) {
            expect(() => message.field(written, 'x'), written).toThrow(
                expect.objectContaining({ kind: 'reserved_field' }),
            );
        }
    }
    const added = message.field('X-A', 'a').field('X-B', 'b');
    expect(added.written(Infinity).text).toContain('X-A: a\r\nX-B: b\r\n');
    expect(() => added.field('x-a', 'c')).toThrow(
        expect.objectContaining({ kind: 'reserved_field' }),
    );
});

test('the recipients are counted as they are named', () => {
    const named = (count: number): Mailbox[] =>
        Array.from({ length: count }, (_, at) => Mailbox.parse(`r${String(at)}@example.org`));
    expect(Recipients.of(named(MOST_RECIPIENTS)).envelope()).toHaveLength(MOST_RECIPIENTS);
    for (const [to, kind] of [
        [[], 'no_recipient'],
        [named(MOST_RECIPIENTS + 1), 'too_many_recipients'],
        [[...named(1), ...named(1)], 'repeated_recipient'],
    ] as const) {
        expect(() => Recipients.of(to), kind).toThrow(expect.objectContaining({ kind }));
    }
    const ascii = Address.parse('a@example.org');
    const wide = Address.parseUtf8('ä@example.org');
    expect(Envelope.of(ascii, [ascii, wide]).needsUtf8).toBe(true);
});

test('a refusal names the stage it came at', () => {
    expect(
        (
            [
                'greeting',
                'hello',
                'starttls',
                'auth',
                'mail',
                'recipient',
                'data',
                'message',
            ] as const
        ).map((stage) => new MailError('refused', { stage }).message),
    ).toEqual([
        'the SMTP server refused in its greeting',
        'the SMTP server refused in its answer to EHLO',
        'the SMTP server refused in its answer to STARTTLS',
        'the SMTP server refused in its answer to AUTH',
        'the SMTP server refused in its answer to MAIL FROM',
        'the SMTP server refused in its answer to RCPT TO',
        'the SMTP server refused in its answer to DATA',
        'the SMTP server refused in its answer to the message',
    ]);
    expect(new MailError('empty').name).toBe('MailError');
});
