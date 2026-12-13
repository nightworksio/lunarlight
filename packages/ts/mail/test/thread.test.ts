import { type HttpResponse } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { Mailbox, Message, MessageId, Recipients } from '../src/index.ts';
import { Api, MOST_GMAIL_BYTES, MOST_ID, VendorError } from '../src/vendors.ts';

const key = (): Secret => Secret.named('PROVIDER_KEY', 'k3y-value');

function letter(): Message {
    return Message.of(
        Mailbox.parseUtf8('Releases <releases@example.org>'),
        Recipients.of([Mailbox.parseUtf8('ops@example.org')], [], []),
        MessageId.parse('<1a2b3c@example.org>'),
        new Date('2026-12-09T10:00:00Z'),
    )
        .subject('Version 2.0 is out')
        .text('Read all about it.');
}

function refused(run: () => unknown): VendorError {
    try {
        run();
    } catch (error) {
        if (error instanceof VendorError) {
            return error;
        }
        throw error;
    }
    throw new Error('it was not refused');
}

/** The parts of a multipart upload, each its head and its body. */
function uploaded(text: string): [string, string][] {
    expect(text.endsWith('--=_form:--\r\n')).toBe(true);
    return text
        .slice(0, -'--=_form:--\r\n'.length)
        .split('--=_form:\r\n')
        .slice(1)
        .map((part) => {
            const at = part.indexOf('\r\n\r\n');
            expect(part.endsWith('\r\n')).toBe(true);
            return [part.slice(0, at), part.slice(at + 4, -2)];
        });
}

test('gmail is sent a thread and the message as a multipart upload', () => {
    const message = letter();
    const request = Api.gmailMe(key()).request(message, { thread: '18c2f1e0a1b2c3d4' });
    expect(request.url.expose()).toBe(
        'https://gmail.googleapis.com/upload/gmail/v1/users/me/messages/send?uploadType=multipart',
    );
    expect(request.headers[0]?.[1].expose()).toBe('multipart/related; boundary="=_form:"');
    expect(uploaded(request.body as string)).toEqual([
        ['Content-Type: application/json; charset=UTF-8', '{"threadId":"18c2f1e0a1b2c3d4"}'],
        ['Content-Type: message/rfc822', message.written(MOST_GMAIL_BYTES).text],
    ]);
    expect(request.repeatable === true).toBe(false);
});

test('a thread gmail could not have given is refused', () => {
    const api = Api.gmailMe(key());
    expect(() => api.request(letter(), { thread: 't'.repeat(MOST_ID) })).not.toThrow();
    for (const thread of ['', 't'.repeat(MOST_ID + 1), 'a b', 'é', 'a"b\r\n', 'a=_form:b']) {
        const error = refused(() => api.request(letter(), { thread }));
        expect([error.kind, error.provider]).toEqual(['bad_thread', 'gmail']);
    }
});

test('a message holding the boundary goes to gmail without a thread alone', () => {
    const message = letter().field('X-Note', 'see =_form: here');
    const api = Api.gmailMe(key());
    expect(() => api.request(message)).not.toThrow();
    const error = refused(() => api.request(message, { thread: 't' }));
    expect([error.kind, error.provider]).toEqual(['holds_boundary', 'gmail']);
});

test('no provider but gmail takes a thread', () => {
    for (const api of [
        Api.postmark(key()),
        Api.resend(key()),
        Api.mailgun('mg.example.org', key()),
        Api.graphMe(key()),
        Api.ses('https://email.eu-west-1.amazonaws.com'),
    ]) {
        const error = refused(() => api.request(letter(), { thread: 't' }));
        expect([error.kind, error.provider]).toEqual(['unsupported', api.provider]);
    }
});

test('gmail hands back the thread it filed the message in, and no other does', () => {
    const success = (body: string): HttpResponse => ({
        status: 200,
        headers: [['Content-Type', 'application/json']],
        body,
    });
    const sent = Api.gmailMe(key()).read(
        success('{"id":"18c2f1e0a1b2c3d5","threadId":"18c2f1e0a1b2c3d4"}'),
    );
    expect([sent.id, sent.thread]).toEqual(['18c2f1e0a1b2c3d5', '18c2f1e0a1b2c3d4']);
    for (const body of [
        '{"id":"x"}',
        '{"id":"x","threadId":""}',
        '{"id":"x","threadId":"a b"}',
        '{"id":"x","threadId":7}',
        `{"id":"x","threadId":"${'t'.repeat(MOST_ID + 1)}"}`,
    ]) {
        const kept = Api.gmailMe(key()).read(success(body));
        expect([kept.id, kept.thread]).toEqual(['x', undefined]);
    }
    expect(Api.resend(key()).read(success('{"id":"x","threadId":"t"}')).thread).toBeUndefined();
});
