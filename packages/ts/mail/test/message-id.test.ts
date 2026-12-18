import type { HttpResponse } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { Api, MOST_ANSWER_BYTES, MOST_ID, MOST_RESEND_BYTES, VendorError } from '../src/vendors.ts';
import { refused } from './vendors.ts';

const key = (): Secret => Secret.named('PROVIDER_KEY', 'k3y-value');
const ID = '4ef9a417-02e9-4d39-ad75-9611e0fcc33c';

function json(
    status: number,
    body: string | null,
    headers: readonly (readonly [string, string])[] = [],
): HttpResponse {
    return { status, headers: [['Content-Type', 'application/json'], ...headers], body };
}

/** What `api` reads Resend's answer `body` with `200` as: the id between its angle brackets. */
function read(api: Api, response: HttpResponse): string | undefined {
    return api.readMessageId(response)?.toString();
}

/** The refusal `api` reads `response` as, which is always one of a message read back. */
function refusal(api: Api, response: HttpResponse): VendorError {
    const error = refused(() => api.readMessageId(response));
    expect(error.readBack).toBe(true);
    expect(error.provider).toBe(api.provider);
    return error;
}

test('resend is asked for the email it sent by its id with no body', () => {
    const request = Api.resend(key()).messageIdRequest(ID);
    expect([request.method, request.url.expose()]).toEqual([
        'GET',
        `https://api.resend.com/emails/${ID}`,
    ]);
    expect(request.headers.map(([name, value]) => `${name}: ${value.expose()}`)).toEqual([
        'Accept: application/json',
        'Authorization: Bearer k3y-value',
    ]);
    expect(request.body).toBeUndefined();
    expect(request.repeatable).not.toBe(true);
    expect(request.mostBytes).toBe(MOST_RESEND_BYTES + MOST_ANSWER_BYTES);

    const elsewhere = Api.resend(key())
        .at('https://resend.test.example/')
        .identified('releases/2.0')
        .most(10)
        .messageIdRequest('a/b?c#d%e');
    expect(elsewhere.url.expose()).toBe('https://resend.test.example/emails/a%2Fb%3Fc%23d%25e');
    expect(elsewhere.headers.map(([name]) => name)).toEqual([
        'Accept',
        'Authorization',
        'User-Agent',
    ]);
    expect(elsewhere.mostBytes).toBe(10 + MOST_ANSWER_BYTES);
});

test('an id resend never gives is refused before anything is sent', () => {
    const api = Api.resend(key());
    expect(() => api.messageIdRequest('i'.repeat(MOST_ID))).not.toThrow();
    for (const id of ['', '.', '..', 'a b', 'é', 'a\nb', 'a\u007f', 'i'.repeat(MOST_ID + 1)]) {
        const error = refused(() => api.messageIdRequest(id));
        expect([error.kind, error.provider, error.readBack]).toEqual(['bad_id', 'resend', true]);
    }
});

test('no provider but resend is asked or read for a message id', () => {
    for (const api of [
        Api.postmark(key()),
        Api.mailgun('mg.example.org', key()),
        Api.graphMe(key()),
        Api.gmailMe(key()),
        Api.ses('https://email.us-east-1.amazonaws.com'),
    ]) {
        const error = refused(() => api.messageIdRequest(ID));
        expect([error.kind, error.provider, error.readBack]).toEqual([
            'unsupported',
            api.provider,
            true,
        ]);
        const documented = json(200, `{"id":"${ID}","message_id":"<a@example.org>"}`);
        expect(refusal(api, documented).kind).toBe('unsupported');
    }
});

test("resend's answer names the message id it wrote, or none yet", () => {
    const api = Api.resend(key());
    expect(read(api, json(200, '{"message_id":"<111-222-333@email.example.com>"}'))).toBe(
        '<111-222-333@email.example.com>',
    );
    expect(read(api, json(200, '{"message_id":"a.b@example.org"}'))).toBe('<a.b@example.org>');
    expect(read(api, json(200, '{"id":"x","message_id":null}'))).toBeUndefined();
    expect(read(api, json(200, '{"id":"x"}'))).toBeUndefined();
    expect(read(api, json(202, '{}'))).toBeUndefined();
    const bytes = { ...json(200, null), body: new TextEncoder().encode('{"message_id":"a@b.c"}') };
    expect(read(api, bytes)).toBe('<a@b.c>');
});

test('a success that names no message id resend writes is refused', () => {
    const api = Api.resend(key());
    for (const body of [
        null,
        '',
        'not json',
        '[]',
        '{"message_id":7}',
        '{"message_id":["<a@example.org>"]}',
        '{"message_id":"not an id"}',
        '{"message_id":"<a@[192.0.2.1]>"}',
        '{"message_id":" <a@example.org>"}',
        '{"message_id":"<a@example.org>","message_id":"<b@example.org>"}',
    ]) {
        const error = refusal(api, json(200, body));
        expect([error.kind, error.answered.status, error.answered.code]).toEqual([
            'bad_answer',
            200,
            undefined,
        ]);
    }
});

test('an answer is read up to the bytes of a message and the rest beside it', () => {
    const api = Api.resend(key()).most(10);
    const bound = 10 + MOST_ANSWER_BYTES;
    const bare = '{"message_id":"<a@example.org>","html":""}';
    const filled = (length: number): string =>
        bare.replace('"html":""', `"html":"${'p'.repeat(length - bare.length)}"`);
    expect(filled(bound)).toHaveLength(bound);
    expect(read(api, json(200, filled(bound)))).toBe('<a@example.org>');
    expect(refusal(api, json(200, filled(bound + 1))).kind).toBe('bad_answer');
});

test('a refusal of the message id is read as a refusal of a message is', () => {
    const api = Api.resend(key());
    const notFound = refusal(
        api,
        json(404, '{"statusCode":404,"name":"not_found","message":"Email not found"}'),
    );
    expect([notFound.kind, notFound.answered.status, notFound.answered.code]).toEqual([
        'refused',
        404,
        'not_found',
    ]);
    expect(notFound.answered.said).toBeDefined();
    const restricted = refusal(api, json(401, '{"name":"restricted_api_key"}'));
    expect([restricted.kind, restricted.answered.code]).toEqual([
        'auth_failed',
        'restricted_api_key',
    ]);
    const limited = refusal(
        api,
        json(429, '{"name":"rate_limit_exceeded"}', [['Retry-After', '2']]),
    );
    expect([limited.kind, limited.answered.retryAfter]).toEqual(['rate_limited', 2_000_000_000n]);
});

test('a refusal of a message to send is not one read back', () => {
    const api = Api.resend(key());
    const error = refused(() => api.read(json(500, '{"name":"application_error"}')));
    expect(error.readBack).toBe(false);
    expect(new VendorError('refused', 'resend', { readBack: false }).readBack).toBe(false);
});
