import { inspect } from 'node:util';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { base64 } from '@nightworksio/lunarlight-encoding';
import { type HttpRequest, type HttpResponse, IdempotencyKey } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { tables, vectorsOf } from '../../tools/files.ts';
import { failures, fields, optional } from '../../tools/vectors.ts';
import { Attachment, MailError, Mailbox, Message, MessageId, Recipients } from '../src/index.ts';
import * as vendors from '../src/vendors.ts';
import {
    AWS_THROTTLED,
    Api,
    type Extras,
    MOST_ANSWER_BYTES,
    MOST_CODE,
    MOST_ID,
    MOST_NAMED_TAG,
    type Provider,
    VENDOR_KINDS,
    VendorError,
    awsErrorName,
} from '../src/vendors.ts';
import { GOOGLE } from '../src/vendors/google.ts';
import { refused } from './vendors.ts';

const key = (): Secret => Secret.named('PROVIDER_KEY', 'k3y-value');
const ses = (): Api => Api.ses('https://email.eu-west-1.amazonaws.com');

function letter(
    to: readonly string[],
    cc: readonly string[] = [],
    bcc: readonly string[] = [],
): Message {
    const read = (texts: readonly string[]): Mailbox[] =>
        texts.map((one) => Mailbox.parseUtf8(one));
    return Message.of(
        Mailbox.parseUtf8('Releases <releases@example.org>'),
        Recipients.of(read(to), read(cc), read(bcc)),
        MessageId.parse('<1a2b3c@example.org>'),
        new Date('2026-12-09T10:00:00Z'),
    )
        .subject('Version 2.0 is out')
        .text('Read all about it.');
}

const message = (): Message =>
    letter(['ops@example.org'], ['lead@example.org'], ['hidden@example.org']);

function shown(request: HttpRequest): string {
    return `${inspect(request)} ${JSON.stringify(request)}`;
}

test('every bound, every word and every sentence is the Rust crate’s', () => {
    const { KINDS: said, ...constants } = tables('mail')['VENDORS'] as Record<string, unknown>;
    const exported: Readonly<Record<string, unknown>> = vendors;
    expect(
        Object.fromEntries(Object.keys(constants).map((name) => [name, exported[name]])),
    ).toEqual(constants);
    const sentences = Object.fromEntries(
        VENDOR_KINDS.map((kind) => [
            kind,
            new VendorError(kind, 'postmark').message.slice('Postmark: '.length),
        ]),
    );
    expect(sentences).toEqual(said);
});

test('an error says its provider, its status, its code, its wait and its sizes, and never its words', () => {
    const limited = new VendorError('rate_limited', 'ses', {
        status: 429,
        code: 'TooManyRequestsException',
        retryAfter: 1_500_000_000n,
        said: 'Email address is not verified',
    });
    expect(limited.message).toBe(
        'Amazon SES: the provider refused for its rate limit or its quota (429 TooManyRequestsException), and asked to wait 1.5 s',
    );
    expect([limited.transient, limited.provider, limited.answered.said]).toEqual([
        true,
        'ses',
        'Email address is not verified',
    ]);
    // A wait below a millionth of a second is written without an exponent, as Rust writes it.
    const short = new VendorError('rate_limited', 'postmark', { status: 429, retryAfter: 100n });
    expect(short.message).toBe(
        'Postmark: the provider refused for its rate limit or its quota (429), and asked to wait 0.0000001 s',
    );
    expect(new VendorError('refused', 'mailgun', { status: 400 }).message).toBe(
        'Mailgun: the provider refused the request (400)',
    );
    expect(new VendorError('too_large', 'graph', { sizes: [3, 2] }).message).toBe(
        'Microsoft Graph: the message is larger than the provider takes: it is 3 bytes, and may be 2',
    );
    expect(new VendorError('too_many_recipients', 'resend', { sizes: [51, 50] }).message).toBe(
        'Resend: the message names more recipients than the provider takes: it is 51 recipients, and may be 50',
    );
    const fault = { id: 'mail.vendors.kind.rate_limited', arguments: {} };
    const of = { id: 'mail.vendors.of', arguments: { provider: 'Postmark', fault } };
    expect(JSON.parse(JSON.stringify(short.said))).toEqual({
        id: 'mail.vendors.wait',
        arguments: {
            fault: { id: 'mail.more.code', arguments: { fault: of, code: 429 } },
            wait: '0.0000001',
        },
    });
    const own: Readonly<Partial<Record<vendors.VendorKind, string>>> = {
        bad_credentials: 'http.credential.refused',
        inline_without_html: 'mail.kind.inline_without_html',
    };
    for (const kind of VENDOR_KINDS) {
        expect(JSON.stringify(new VendorError(kind, 'resend').said)).toContain(
            `"id":"${own[kind] ?? `mail.vendors.kind.${kind}`}"`,
        );
    }
    const transient = VENDOR_KINDS.filter((kind) => new VendorError(kind, 'resend').transient);
    expect(transient).toEqual(['rate_limited', 'provider_down', 'transient']);
});

test('each provider is reached at its own base, and another only where it is https', () => {
    expect(Api.postmark(key()).base).toBe(vendors.POSTMARK_API);
    expect(Api.mailgun('mg.example.org', key()).at(vendors.MAILGUN_AU_API).base).toBe(
        vendors.MAILGUN_AU_API,
    );
    expect(ses().base).toBe('https://email.eu-west-1.amazonaws.com');
    expect(Api.ses('https://email.eu-west-1.amazonaws.com/').provider).toBe('ses');
    expect(Api.resend(key()).at('http://localhost:8025').base).toBe('http://localhost:8025');
    for (const base of ['http://mail.example', 'https://mail.example/?q', '']) {
        expect(refused(() => Api.postmark(key()).at(base)).kind).toBe('bad_url');
    }
    expect(refused(() => Api.mailgun('-mg.example.org', key())).kind).toBe('bad_domain');
    expect(Api.gmail('u@example.org', key()).base).toBe(vendors.GMAIL_API);
    expect(Api.gmailMe(key()).provider).toBe('gmail');
    for (const user of ['', '.', '..']) {
        expect(refused(() => Api.graph(user, key())).kind).toBe('bad_user');
        const gmail = refused(() => Api.gmail(user, key()));
        expect([gmail.kind, gmail.provider]).toEqual(['bad_user', 'gmail']);
    }
});

test('no credential is shown by an API or its request', () => {
    const apis = [
        Api.postmark(key()),
        Api.resend(key()),
        Api.mailgun('mg.example.org', key()),
        Api.graphMe(key()),
        Api.gmailMe(key()),
    ];
    for (const api of apis) {
        const request = api.request(message().bccWritten());
        for (const text of [shown(request), inspect(api), JSON.stringify(api)]) {
            expect(text).not.toContain('k3y-value');
            expect(text).not.toContain(base64(utf8('api:k3y-value')));
        }
    }
    expect(inspect(Api.resend(key()))).toBe(
        "Api { provider: 'resend', base: 'https://api.resend.com' }",
    );
    const basic = Api.mailgun('mg.example.org', Secret.of('k')).request(message());
    expect(basic.headers.find(([name]) => name === 'Authorization')?.[1].redacted()).toBe(
        'Basic [REDACTED]',
    );
});

test('a Mailgun key HTTP Basic cannot carry is refused when it is given', () => {
    for (const uncarried of ['k3y\nvalue', 'k3y\u007f', '\tk3y']) {
        const error = refused(() => Api.mailgun('mg.example.org', Secret.of(uncarried)));
        expect([error.kind, error.provider]).toEqual(['bad_credentials', 'mailgun']);
    }
    // A domain that is no host is refused first, as it is the caller's own text and no secret.
    expect(refused(() => Api.mailgun('mg/example.org', Secret.of('k\n'))).kind).toBe('bad_domain');
});

test('a token a header cannot carry as it is is refused when it is given', () => {
    for (const uncarried of [
        't0ken\n',
        't0ken\r\nX-Other: 1',
        ' t0ken',
        't0ken ',
        '',
        't\u00f6ken',
    ]) {
        const token = Secret.of(uncarried);
        for (const [made, provider] of [
            [() => Api.postmark(token), 'postmark'],
            [() => Api.resend(token), 'resend'],
            [() => Api.graphMe(token), 'graph'],
            [() => Api.graph('u@example.org', token), 'graph'],
            [() => Api.gmailMe(token), 'gmail'],
            [() => Api.gmail('u@example.org', token), 'gmail'],
        ] as const) {
            const error = refused(made);
            expect([error.kind, error.provider], JSON.stringify(uncarried)).toEqual([
                'bad_credentials',
                provider,
            ]);
        }
    }
    // A user that names no mailbox is refused first, as it is the caller's own text and no secret.
    expect(refused(() => Api.graph('..', Secret.of('t\n'))).kind).toBe('bad_user');
    expect(refused(() => Api.gmail('..', Secret.of('t\n'))).kind).toBe('bad_user');
});

test('gmail is sent the message whole as an upload, from its user or from me', () => {
    const written = message().bccWritten();
    const request = Api.gmail('releases@example.org', key()).request(written);
    expect(request.url.expose()).toBe(
        'https://gmail.googleapis.com/upload/gmail/v1/users/releases%40example.org/messages/send?uploadType=media',
    );
    expect(request.headers.map(([name, value]) => `${name}: ${value.expose()}`)).toEqual([
        'Content-Type: message/rfc822',
        'Accept: application/json',
        'Authorization: Bearer k3y-value',
    ]);
    const mime = written.written(vendors.MOST_GMAIL_BYTES).text;
    expect(request.body).toBe(mime);
    expect(mime).toContain('\r\nBcc: <hidden@example.org>\r\n');
    const me = Api.gmailMe(key())
        .tracking(false)
        .request(letter(['ops@example.org']));
    expect(me.url.expose()).toBe(
        'https://gmail.googleapis.com/upload/gmail/v1/users/me/messages/send?uploadType=media',
    );
    for (const api of [Api.graphMe(key()), Api.gmailMe(key())]) {
        const error = refused(() => api.request(message()));
        expect([error.kind, error.provider]).toEqual(['blind_unwritten', api.provider]);
    }
});

test('an inline part needs html through every provider', () => {
    const logo = Attachment.of('logo.png', 'image/png', new Uint8Array([1])).inline(
        'logo@example.org',
    );
    const written = letter(['ops@example.org']).attach(logo);
    const apis = [
        Api.postmark(key()),
        Api.resend(key()),
        Api.mailgun('mg.example.org', key()),
        Api.graphMe(key()),
        Api.gmailMe(key()),
        ses(),
    ];
    for (const api of apis) {
        expect(refused(() => api.request(written)).kind).toBe('inline_without_html');
    }
});

test('a request over its bound is refused by its length before anything is encoded', () => {
    const written = letter(['ops@example.org']).attach(
        Attachment.of('data.bin', 'application/octet-stream', new Uint8Array(3000)),
    );
    for (const api of [Api.postmark(key()), Api.resend(key())]) {
        const length = utf8(String(api.request(written).body)).length;
        expect(api.most(length).request(written).method).toBe('POST');
        expect(refused(() => api.most(length - 1).request(written)).answered.sizes).toEqual([
            length,
            length - 1,
        ]);
    }
    const mime = utf8(written.written(Number.MAX_SAFE_INTEGER).text).length;
    for (const api of [
        Api.mailgun('mg.example.org', key()),
        Api.graphMe(key()),
        Api.gmailMe(key()),
        ses(),
    ]) {
        expect(refused(() => api.most(mime - 1).request(written)).answered.sizes).toEqual([
            mime,
            mime - 1,
        ]);
    }
});

test('what a provider does not take is refused rather than left out', () => {
    const idempotencyKey = IdempotencyKey.new('k');
    const cases: [Api, Extras][] = [
        [Api.postmark(key()).configurationSet('c'), {}],
        [Api.postmark(key()).requiringTls(), {}],
        [Api.mailgun('mg.example.org', key()), { idempotencyKey }],
        [Api.graphMe(key()), { tags: ['t'] }],
        [Api.gmailMe(key()), { tags: ['t'] }],
        [Api.gmailMe(key()), { metadata: [['k', 'v']] }],
        [Api.gmailMe(key()), { idempotencyKey }],
        [Api.gmailMe(key()).tracking(true), {}],
        [Api.gmailMe(key()).stream('s'), {}],
    ];
    for (const [api, extras] of cases) {
        expect(refused(() => api.request(letter(['ops@example.org']), extras)).kind).toBe(
            'unsupported',
        );
    }
});

test('a tag or a metadata entry a provider does not take is refused', () => {
    const cases: [Api, Extras][] = [
        [Api.postmark(key()), { tags: ['a\nb'] }],
        [Api.postmark(key()), { metadata: [['k', 'a\tb']] }],
        [Api.postmark(key()), { metadata: [['', 'v']] }],
        [Api.postmark(key()), { metadata: Array.from({ length: 11 }, (_, at) => [`k${at}`, 'v']) }],
        [Api.mailgun('mg.example.org', key()), { tags: [''] }],
        [Api.mailgun('mg.example.org', key()), { tags: ['é'] }],
        [Api.mailgun('mg.example.org', key()), { tags: ['t'.repeat(129)] }],
        [Api.mailgun('mg.example.org', key()), { metadata: [['k', 'a\r\nb']] }],
        [Api.mailgun('mg.example.org', key()), { metadata: [['', 'v']] }],
        [Api.mailgun('mg.example.org', key()), { tags: ['--=_form:--'] }],
        [Api.mailgun('mg.example.org', key()), { tags: ['--'] }],
        [Api.mailgun('mg.example.org', key()), { tags: ['a=_form:'] }],
        [Api.mailgun('mg.example.org', key()), { metadata: [['k', '--=_form:--']] }],
        [Api.mailgun('mg.example.org', key()), { metadata: [['k', 'x =_form: y']] }],
        [
            Api.mailgun('mg.example.org', key()),
            {
                metadata: [
                    ['k', '1'],
                    ['k', '2'],
                ],
            },
        ],
        [ses(), { metadata: [['n'.repeat(257), 'v']] }],
        [ses(), { metadata: [['n', 'v'.repeat(257)]] }],
        [ses(), { metadata: [['', 'v']] }],
    ];
    for (const [api, extras] of cases) {
        expect(refused(() => api.request(message().bccWritten(), extras)).kind).toBe('bad_tag');
    }
    const fine = Api.postmark(key()).request(message(), {
        metadata: [['k'.repeat(20), 'é'.repeat(80)]],
        tags: ['t'.repeat(1000)],
    });
    expect(fine.method).toBe('POST');
    const dashed = Api.mailgun('mg.example.org', key()).request(message(), {
        tags: ['-release', 'a--b', '=_form'],
        metadata: [
            ['k', '-'],
            ['j', 'x--y'],
        ],
    });
    expect(dashed.method).toBe('POST');
});

test('no field of the caller’s own is read as the form’s delimiter', () => {
    const api = Api.mailgun('mg.example.org', key());
    const plain = (): Message => letter(['ops@example.org']);
    const delimiter = plain().field('--=_form', '');
    expect(delimiter.written(Number.MAX_SAFE_INTEGER).text).toContain('\r\n--=_form:\r\n');
    for (const written of [
        delimiter,
        plain().field('X-Note', 'see =_form: here'),
        plain().subject('--=_form:--'),
    ]) {
        const error = refused(() => api.request(written));
        expect([error.kind, error.provider]).toEqual(['holds_boundary', 'mailgun']);
    }
    for (const near of [
        plain().field('--=_form-x', ''),
        plain().field('X-Note', '=_form -- =_form'),
    ]) {
        expect(api.request(near).method).toBe('POST');
    }
});

test('a name stays one quoted string, and none that could close it reaches a request', () => {
    const written = letter(['"Ops, Team" <team@example.org>']);
    const body = JSON.parse(String(Api.postmark(key()).request(written).body)) as { To: string };
    expect(body.To).toBe('"Ops, Team" <team@example.org>');
    for (const text of [
        '"Ops \\" <other@example.com>" <team@example.org>',
        'Ops <other@example.com> <team@example.org>',
    ]) {
        expect(() => Mailbox.parseUtf8(text)).toThrow(MailError);
    }
});

function answered(
    provider: Provider,
    status: number,
    body: Uint8Array | string | null,
    headers: readonly (readonly [string, string])[] = [],
): VendorError | string | undefined {
    const apis: Record<Provider, Api> = {
        postmark: Api.postmark(key()),
        resend: Api.resend(key()),
        mailgun: Api.mailgun('mg.example.org', key()),
        graph: Api.graphMe(key()),
        gmail: Api.gmailMe(key()),
        ses: ses(),
    };
    const api = apis[provider];
    try {
        return api.read({ status, headers, body } satisfies HttpResponse).id;
    } catch (error) {
        return error as VendorError;
    }
}

test('a success is read from bytes, and an id that cannot be kept is dropped', () => {
    expect(answered('resend', 200, utf8('{"id":"abc"}'))).toBe('abc');
    expect(answered('resend', 200, `{"id":"${'i'.repeat(MOST_ID)}"}`)).toBe('i'.repeat(MOST_ID));
    for (const body of [
        new Uint8Array([0x7b, 0xff, 0x7d]),
        '["id"]',
        `{"id":"${'i'.repeat(MOST_ID + 1)}"}`,
        `{"id":"x","pad":"${' '.repeat(MOST_ANSWER_BYTES)}"}`,
    ]) {
        expect(answered('resend', 200, body)).toBeUndefined();
    }
});

test('a refusal is named by its status where its code names nothing', () => {
    const kinds = [
        [408, 'transient'],
        [420, 'refused'],
        [502, 'provider_down'],
    ].map(([status]) => (answered('resend', Number(status), null) as VendorError).kind);
    expect(kinds).toEqual(['transient', 'refused', 'provider_down']);
    const limited = answered('mailgun', 420, null, [['Retry-After', '60']]) as VendorError;
    expect([limited.kind, limited.answered.retryAfter, limited.answered.said]).toEqual([
        'rate_limited',
        60_000_000_000n,
        undefined,
    ]);
    const long = answered('resend', 422, `{"name":"${'c'.repeat(MOST_CODE + 1)}"}`) as VendorError;
    expect(long.answered.code).toBeUndefined();
    const named = answered('resend', 422, '{"name":"toString"}') as VendorError;
    expect([named.kind, named.answered.code]).toEqual(['refused', 'toString']);
    const unnamed = answered('ses', 500, '') as VendorError;
    expect([unnamed.kind, unnamed.answered.code]).toEqual(['provider_down', undefined]);
    const flat = answered('graph', 400, '{"error":"ErrorInvalidRecipients"}') as VendorError;
    expect([flat.kind, flat.answered.code]).toEqual(['refused', undefined]);
});

test('tracking is asked for each way where the provider takes it', () => {
    const fields = (on: boolean): string =>
        String(Api.mailgun('mg.example.org', key()).tracking(on).request(message()).body);
    expect(fields(true)).toContain('name="o:tracking-opens"\r\n\r\nyes\r\n');
    expect(fields(false)).toContain('name="o:tracking-clicks"\r\n\r\nno\r\n');
    const overrides = (on: boolean): unknown =>
        (
            JSON.parse(String(ses().tracking(on).request(message()).body)) as {
                ConfigurationOverrides: { Tracking: unknown };
            }
        ).ConfigurationOverrides.Tracking;
    expect(overrides(false)).toEqual({
        ClickTrackingEnabled: 'DISABLED',
        OpenTrackingEnabled: 'DISABLED',
    });
    expect(overrides(true)).toEqual({
        ClickTrackingEnabled: 'ENABLED',
        OpenTrackingEnabled: 'ENABLED',
    });
});

test('what a provider said is kept as an excerpt with its credentials withheld', () => {
    const error = answered(
        'resend',
        401,
        '{"name":"validation_error","message":"API key is invalid: api_key=re_123456789abcdefghijklmnopqrstu"}',
    ) as VendorError;
    expect(error.answered.said).toContain('API key is invalid');
    expect(error.answered.said).not.toContain('re_123456789abcdefghijklmnopqrstu');
    expect(error.message).not.toContain('API key');
});

test('gmail names its refusal by the reason of its first error alone', () => {
    const reasoned = (status: number, body: string): VendorError =>
        answered('gmail', status, body) as VendorError;
    const first = reasoned(
        403,
        '{"error":{"errors":[{"reason":"rateLimitExceeded"},{"reason":"domainPolicy"}],"code":403}}',
    );
    expect([first.kind, first.answered.code]).toEqual(['rate_limited', 'rateLimitExceeded']);
    for (const body of [
        '{"error":{"errors":[]}}',
        '{"error":{"errors":{"reason":"rateLimitExceeded"}}}',
        '{"error":{"errors":{"0":{"reason":"rateLimitExceeded"}}}}',
        '{"error":{"errors":[{"reason":7}]}}',
        '{"error":{"errors":["rateLimitExceeded"]}}',
        '{"error":{"code":"rateLimitExceeded"}}',
        '{"errors":[{"reason":"rateLimitExceeded"}]}',
    ]) {
        const error = reasoned(403, body);
        expect([error.kind, error.answered.code], body).toEqual(['auth_failed', undefined]);
    }
    const graph = answered(
        'graph',
        403,
        '{"error":{"errors":[{"reason":"rateLimitExceeded"}]}}',
    ) as VendorError;
    expect(graph.kind).toBe('auth_failed');
    expect(answered('gmail', 200, '{"id":"18c2f1e0a1b2c3d4","threadId":"18c2"}')).toBe(
        '18c2f1e0a1b2c3d4',
    );
});

test('each code a provider names is the kind it names, whatever the status', () => {
    const cases: readonly [Provider, string, string][] = [
        ['postmark', '{"ErrorCode":406}', 'rejected_recipient'],
        ['postmark', '{"ErrorCode":10}', 'auth_failed'],
        ['postmark', '{"ErrorCode":1480}', 'auth_failed'],
        ['graph', '{"error":{"code":"ErrorInvalidRecipients"}}', 'rejected_recipient'],
        ['graph', '{"error":{"code":"ErrorMessageSizeExceeded"}}', 'too_large'],
        ['gmail', '{"error":{"errors":[{"reason":"dailyLimitExceeded"}]}}', 'refused'],
        ['gmail', '{"error":{"errors":[{"reason":"keyInvalid"}]}}', 'auth_failed'],
        ['gmail', '{"error":{"errors":[{"reason":"UNAVAILABLE"}]}}', 'provider_down'],
        ['gmail', '{"error":{"errors":[{"reason":"backendError"}]}}', 'provider_down'],
        ['gmail', '{"error":{"errors":[{"reason":"rateLimitExceeded"}]}}', 'rate_limited'],
        ['gmail', '{"error":{"errors":[{"reason":"userRateLimitExceeded"}]}}', 'rate_limited'],
        ['resend', '{"name":"concurrent_idempotent_requests"}', 'transient'],
        ...[
            'AccessDeniedException',
            'ExpiredTokenException',
            'IncompleteSignature',
            'InvalidSignatureException',
            'MissingAuthenticationTokenException',
            'NotAuthorized',
            'UnrecognizedClientException',
        ].map((code): [Provider, string, string] => ['ses', `{"__type":"${code}"}`, 'auth_failed']),
        ...AWS_THROTTLED.map((code): [Provider, string, string] => [
            'ses',
            `{"__type":"${code}"}`,
            'rate_limited',
        ]),
        ['ses', '{"__type":"Under_score"}', 'refused'],
        ['ses', '{"__type":"aws#"}', 'refused'],
    ];
    for (const [provider, body, kind] of cases) {
        expect((answered(provider, 400, body) as VendorError).kind, body).toBe(kind);
    }
    // A code of one provider names nothing at another.
    expect((answered('resend', 400, '{"name":"NotAuthorized"}') as VendorError).kind).toBe(
        'refused',
    );
    expect((answered('resend', 400, '{"name":"ThrottlingException"}') as VendorError).kind).toBe(
        'refused',
    );
    expect((answered('resend', 400, '{"name":"rateLimitExceeded"}') as VendorError).kind).toBe(
        'refused',
    );
});

test('a validation error of Resend is a refusal at 403 alone, and at another provider none', () => {
    const kind = (provider: Provider, status: number, body: string): string =>
        (answered(provider, status, body) as VendorError).kind;
    expect(kind('resend', 403, '{"name":"validation_error"}')).toBe('refused');
    expect(kind('resend', 401, '{"name":"validation_error"}')).toBe('auth_failed');
    expect(kind('graph', 403, '{"error":{"code":"validation_error"}}')).toBe('auth_failed');
});

test('a code is a word, of at most its bound, and a number of Postmark is digits alone', () => {
    const code = (provider: Provider, body: string): string | undefined =>
        (answered(provider, 400, body) as VendorError).answered.code;
    expect(code('resend', `{"name":"${'c'.repeat(MOST_CODE)}"}`)).toBe('c'.repeat(MOST_CODE));
    expect(code('resend', '{"name":"a-b"}')).toBeUndefined();
    expect(code('resend', '{"name":"a b"}')).toBeUndefined();
    expect(code('postmark', '{"ErrorCode":300}')).toBe('300');
    expect(code('postmark', '{"ErrorCode":1e3}')).toBeUndefined();
    expect(code('postmark', '{"ErrorCode":"300"}')).toBeUndefined();
});

test('an answer is read up to its bound, and past it not at all', () => {
    const body = (length: number): string => {
        const start = '{"name":"limited","pad":"';
        return `${start}${' '.repeat(length - start.length - 2)}"}`;
    };
    const code = (length: number): string | undefined =>
        (answered('resend', 400, body(length)) as VendorError).answered.code;
    expect(code(MOST_ANSWER_BYTES)).toBe('limited');
    expect(code(MOST_ANSWER_BYTES + 1)).toBeUndefined();
});

test('the wait a provider asks for is kept where trying again helps, and nowhere else', () => {
    const wait = [['Retry-After', '60']] as const;
    const retry = (status: number): bigint | undefined =>
        (answered('resend', status, null, wait) as VendorError).answered.retryAfter;
    expect([408, 429, 503].map(retry)).toEqual([60_000_000_000n, 60_000_000_000n, 60_000_000_000n]);
    expect([400, 401, 413].map(retry)).toEqual([undefined, undefined, undefined]);
});

test('Microsoft Graph gives no id, whatever its body holds', () => {
    expect(answered('graph', 202, '{"id":"abc"}')).toBeUndefined();
    expect(answered('postmark', 200, '{"MessageID":"abc"}')).toBe('abc');
});

test('a vendor error is named as one', () => {
    expect(new VendorError('refused', 'resend').name).toBe('VendorError');
});

test('a tag or a metadata entry at each bound a provider takes is sent', () => {
    const mailgun = Api.mailgun('mg.example.org', key());
    const sent = (api: Api, extras: Extras): string => String(api.request(message(), extras).body);
    const most = 'v'.repeat(vendors.MOST_MAILGUN_OPTIONS - 'v:k'.length);
    const cases: [Api, Extras][] = [
        [ses(), { metadata: [['n'.repeat(MOST_NAMED_TAG), 'v'.repeat(MOST_NAMED_TAG)]] }],
        [
            ses(),
            {
                metadata: [
                    ['k', '1'],
                    ['K', '2'],
                ],
            },
        ],
        [Api.postmark(key()), { metadata: [['k', '']] }],
        [
            Api.postmark(key()),
            { metadata: Array.from({ length: 10 }, (_, at): [string, string] => [`k${at}`, 'v']) },
        ],
        [mailgun, { tags: ['a', 't'.repeat(vendors.MOST_MAILGUN_TAG)] }],
        [
            mailgun,
            {
                metadata: [
                    ['k', '1'],
                    ['K', '2'],
                ],
            },
        ],
        [mailgun, { metadata: [['k', most]] }],
    ];
    for (const [api, extras] of cases) {
        expect(sent(api, extras).length, JSON.stringify(extras).slice(0, 80)).toBeGreaterThan(0);
    }
    for (const [api, extras] of [
        [Api.postmark(key()), { tags: [''] }],
        [mailgun, { metadata: [['k', `${most}v`]] }],
    ] as const) {
        expect(refused(() => api.request(message(), extras)).kind).toBe('bad_tag');
    }
    // No tag is sent where none is given.
    expect(sent(Api.postmark(key()), {})).not.toContain('"Tag"');
    expect(sent(mailgun, {})).not.toContain('o:tag');
});

test('Postmark is sent an empty text where it is the only body', () => {
    const empty = message().text('');
    const body = JSON.parse(String(Api.postmark(key()).request(empty).body)) as {
        TextBody?: string;
    };
    expect(body.TextBody).toBe('');
});

test('each base a provider names is its own', () => {
    const mailgun = Api.mailgun('mg.example.org', key()).at(vendors.MAILGUN_EU_API);
    expect(mailgun.request(message()).url.expose()).toBe(
        'https://api.eu.mailgun.net/v3/mg.example.org/messages.mime',
    );
    // Amazon SES's endpoint in a region is `https://email.<region>.amazonaws.com`, signed for `ses`.
    expect([vendors.SES_ENDPOINT, vendors.SES_SERVICE]).toEqual(['email', 'ses']);
});

test('the error a refusal of AWS’s names is the one vectors/aws/error-name holds', async () => {
    const cases = vectorsOf('aws').filter(({ path }) => path.startsWith('error-name/'));
    expect(cases.length).toBeGreaterThan(15);
    const named = (input: Readonly<Record<string, unknown>>): string | null => {
        const asked = fields(input['error_name'], ['header', 'body']);
        const header = optional(asked['header']);
        const body = optional(asked['body']);
        const response = {
            status: 400,
            headers: header === undefined ? [] : [['X-Amzn-ErrorType', header] as const],
            body: body ?? null,
        } satisfies HttpResponse;
        return awsErrorName(response) ?? null;
    };
    expect(await failures(cases, named)).toEqual([]);
});

test('a header that names nothing is not passed over for the body of a refusal of SES’s', () => {
    const headed = answered('ses', 400, '{"__type":"ThrottlingException"}', [
        ['X-Amzn-ErrorType', 'Not_A_Name'],
    ]) as VendorError;
    expect([headed.kind, headed.answered.code]).toEqual(['refused', undefined]);
});

test('Google words mean what lunarlight-vendors says they mean', () => {
    expect(Object.fromEntries(GOOGLE)).toEqual(tables('vendors')['GOOGLE']);
});
