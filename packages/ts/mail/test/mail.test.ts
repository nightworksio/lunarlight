import { inspect } from 'node:util';

import { utf8 } from '@nightworksio/lunarlight-bytes';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { ATEXT } from '../src/characters.ts';
import * as mail from '../src/index.ts';
import {
    Address,
    Attachment,
    Auth,
    Dialogue,
    Envelope,
    KINDS,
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
    port,
    quotedPrintable,
    unstructuredField,
} from '../src/index.ts';

test('every kind has a sentence of its own', () => {
    const sentences = KINDS.map((kind) => new MailError(kind).message);
    expect(new Set(sentences).size).toBe(35);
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
    expect(new MailError('too_large', { sizes: [10, 5] }).message).toBe(
        'the message is larger than it may be: it is 10 bytes, and may be 5',
    );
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
    expect(() => Mailbox.parse('Name a@example.org>')).toThrow(MailError);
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
