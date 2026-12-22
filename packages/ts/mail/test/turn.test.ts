import { inspect } from 'node:util';

import {
    HeaderError,
    HttpError,
    type HttpResponse,
    UNANSWERED,
    type Unanswered,
} from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { Attachment, Mailbox, Message, MessageId, Recipients } from '../src/index.ts';
import {
    Api,
    type Extras,
    type Next,
    Outcome,
    type Provider,
    type TurnOptions,
    VENDOR_KINDS,
    VendorError,
    Waiting,
    inTurn,
} from '../src/vendors.ts';

const key = (): Secret => Secret.named('PROVIDER_KEY', 'k3y-value');

function letter(to: string, bcc: readonly string[] = []): Message {
    return Message.of(
        Mailbox.parseUtf8('Releases <releases@example.org>'),
        Recipients.of(
            [Mailbox.parseUtf8(to)],
            [],
            bcc.map((one) => Mailbox.parseUtf8(one)),
        ),
        MessageId.parse('<1a2b3c@example.org>'),
        new Date('2026-12-09T10:00:00Z'),
    )
        .subject('Version 2.0 is out')
        .text('Read all about it.');
}

const message = (): Message => letter('ops@example.org');

const apis = (): Api[] => [
    Api.postmark(key()),
    Api.resend(key()),
    Api.mailgun('mg.example.org', key()),
];

function response(status: number, body = '{}'): HttpResponse {
    return { status, headers: [['Content-Type', 'application/json']], body };
}

const taken = (id: string): HttpResponse => response(200, JSON.stringify({ id, MessageID: id }));

/** The account a client gives of a request to `url` that went unanswered as `how` says. */
const silent = (how: Unanswered, url: string): HttpError =>
    new HttpError(how, url, 'nothing answered');

/**
 * The turn carried out with `answers` in order, a request that goes unanswered failing on its own
 * URL: the provider each request was for, and the outcome.
 */
function turned(
    from: readonly Api[],
    sent: Message,
    answers: readonly (HttpResponse | Unanswered)[],
    extras: Extras = {},
    options: TurnOptions = {},
): [Provider[], Outcome] {
    const left = [...answers];
    const asked: Provider[] = [];
    let next: Next = inTurn(from, sent, extras, options);
    while (next instanceof Waiting) {
        asked.push(next.api.provider);
        const came = left.shift();
        if (came === undefined) {
            throw new Error('no answer for a request');
        }
        next =
            typeof came === 'string'
                ? next.unanswered(silent(came, next.request.url.expose()))
                : next.answered(came);
    }
    expect(left).toEqual([]);
    return [asked, next];
}

const kinds = (outcome: Outcome): [Provider, string][] =>
    outcome.refusals.map((refused) => [refused.provider, refused.kind]);

test('the first provider that takes the message ends the turn', () => {
    const [asked, outcome] = turned(apis(), message(), [taken('p-1')]);
    expect(asked).toEqual(['postmark']);
    expect(outcome.sent).toEqual({ provider: 'postmark', id: 'p-1' });
    expect([outcome.refusals, outcome.perhapsSent]).toEqual([[], []]);
});

test('a refusal of the provider’s own asks the next', () => {
    for (const [status, body, kind] of [
        [503, '{}', 'provider_down'],
        [429, '{}', 'rate_limited'],
        [401, '{}', 'auth_failed'],
        [408, '{}', 'transient'],
        [413, '{}', 'too_large'],
        [422, '{"ErrorCode":300,"Message":"Invalid email request"}', 'refused'],
    ] as const) {
        const [asked, outcome] = turned(apis(), message(), [response(status, body), taken('r-1')]);
        expect(asked).toEqual(['postmark', 'resend']);
        expect(outcome.sent?.provider).toBe('resend');
        expect(kinds(outcome)).toEqual([['postmark', kind]]);
        expect(outcome.refusals[0]?.answered.status).toBe(status);
    }
});

test('a refused recipient ends the turn and no other provider is asked', () => {
    const inactive = '{"ErrorCode":406,"Message":"marked as inactive"}';
    const [asked, outcome] = turned(apis(), message(), [response(422, inactive)]);
    expect(asked).toEqual(['postmark']);
    expect(outcome.sent).toBeUndefined();
    expect(kinds(outcome)).toEqual([['postmark', 'rejected_recipient']]);
    expect(outcome.perhapsSent).toEqual([]);
});

test('a provider that cannot carry the message is passed over unasked', () => {
    const from = [Api.graphMe(key()), Api.postmark(key()), Api.mailgun('mg.example.org', key())];
    const blind = letter('jöran@example.org', ['hidden@example.org']);
    const [asked, outcome] = turned(from, blind, [taken('m-1')]);
    expect(asked).toEqual(['mailgun']);
    expect(outcome.sent?.id).toBe('m-1');
    expect(kinds(outcome)).toEqual([
        ['graph', 'ascii_only'],
        ['postmark', 'ascii_only'],
    ]);
    const [tagged, labelled] = turned(from, message(), [taken('m-2')], {
        tags: ['release', '2.0'],
    });
    expect(tagged).toEqual(['mailgun']);
    expect(kinds(labelled)).toEqual([
        ['graph', 'unsupported'],
        ['postmark', 'bad_tag'],
    ]);
});

test('an inline part with no html ends the turn before anything is sent', () => {
    const logo = Attachment.of('logo.png', 'image/png', new Uint8Array([1])).inline(
        'logo@example.org',
    );
    const [asked, outcome] = turned(apis(), message().attach(logo), []);
    expect(asked).toEqual([]);
    expect(kinds(outcome)).toEqual([['postmark', 'inline_without_html']]);
});

test('a request that never left asks the next', () => {
    for (const how of ['unsendable', 'refused', 'unconnected'] as const) {
        const [asked, outcome] = turned(apis(), message(), [how, taken('r-1')]);
        expect(asked).toEqual(['postmark', 'resend']);
        expect(outcome.sent?.provider).toBe('resend');
        expect(outcome.refusals[0]?.unanswered).toBe(how);
        // The refusal keeps the client's account, of the request it was for.
        const by = outcome.refusals[0]?.answered.unansweredBy;
        const told = silent(how, 'https://api.postmarkapp.com/email');
        expect(by).toBeInstanceOf(HttpError);
        expect([by?.kind, by?.url, by?.reason]).toEqual([how, told.url, told.reason]);
        expect(kinds(outcome)).toEqual([['postmark', 'unanswered']]);
    }
});

test('a request that may have been taken asks the next, and is named', () => {
    for (const how of ['broken', 'timed_out'] as const) {
        const [asked, outcome] = turned(apis(), message(), [how, taken('r-1')]);
        expect(asked).toEqual(['postmark', 'resend']);
        expect(outcome.sent?.provider).toBe('resend');
        expect(outcome.refusals[0]?.unanswered).toBe(how);
        expect(outcome.perhapsSent).toEqual(['postmark']);
        const [all, none] = turned(apis(), message(), [how, response(503), how]);
        expect(all).toHaveLength(3);
        expect([none.sent, none.perhapsSent]).toEqual([undefined, ['postmark', 'mailgun']]);
    }
});

test('at most once, a request that may have been taken ends the turn', () => {
    const atMostOnce = { atMostOnce: true };
    for (const how of ['broken', 'timed_out'] as const) {
        const [asked, outcome] = turned(apis(), message(), [how], {}, atMostOnce);
        expect(asked).toEqual(['postmark']);
        expect(outcome.sent).toBeUndefined();
        expect(outcome.refusals[0]?.unanswered).toBe(how);
        expect(outcome.perhapsSent).toEqual(['postmark']);
    }
    for (const how of ['refused', 'unconnected'] as const) {
        const [asked, outcome] = turned(apis(), message(), [how, taken('r-1')], {}, atMostOnce);
        expect(asked).toEqual(['postmark', 'resend']);
        expect(outcome.perhapsSent).toEqual([]);
    }
});

test('where every provider refuses, each refusal is kept in turn', () => {
    const [asked, outcome] = turned(apis(), message(), [
        response(503),
        response(429),
        'unconnected',
    ]);
    expect(asked).toEqual(['postmark', 'resend', 'mailgun']);
    expect(kinds(outcome)).toEqual([
        ['postmark', 'provider_down'],
        ['resend', 'rate_limited'],
        ['mailgun', 'unanswered'],
    ]);
    expect([outcome.sent, outcome.perhapsSent]).toEqual([undefined, []]);
    const [none, empty] = turned([], message(), []);
    expect([none, empty.sent, empty.refusals, empty.perhapsSent]).toEqual([[], undefined, [], []]);
});

test('a waiting turn names its api and the refusals before it, and shows no credential', () => {
    const from = [Api.postmark(key()), Api.ses('https://email.eu-west-1.amazonaws.com')];
    const first = inTurn(from, message());
    if (!(first instanceof Waiting)) {
        throw new Error('a request for the first provider');
    }
    expect(first.refusals).toEqual([]);
    expect(`${inspect(first)} ${JSON.stringify(first)}`).not.toContain('k3y-value');
    const second = first.answered(response(500));
    if (!(second instanceof Waiting)) {
        throw new Error('a request for the second provider');
    }
    expect(second.api.base).toBe('https://email.eu-west-1.amazonaws.com');
    expect(second.request.headers.some(([name]) => name === 'Authorization')).toBe(false);
    expect(second.refusals.map((refused) => refused.kind)).toEqual(['provider_down']);
});

test('a header no client sends is thrown where its request is made, as the API throws it', () => {
    const bad = Api.postmark(key()).identified('acme\r\nX-Other: 1');
    expect(() => inTurn([bad, Api.resend(key())], message())).toThrow(HeaderError);
});

test('a request that went unanswered says how far it got', () => {
    for (const how of UNANSWERED) {
        const by = silent(how, 'https://gmail.googleapis.com/send');
        const error = new VendorError('unanswered', 'gmail', { unansweredBy: by });
        expect(error.message).toBe(`Gmail: the request got no answer (${how})`);
        expect(error.unanswered).toBe(how);
        expect(error.answered.unansweredBy).toBe(by);
        expect(error.cause).toBeUndefined();
        expect(error.transient, how).toBe(!['unsendable', 'refused'].includes(how));
        expect(error.perhapsTaken, how).toBe(['broken', 'timed_out'].includes(how));
        expect(error.elsewhere).toBe(true);
    }
    for (const kind of VENDOR_KINDS) {
        const error = new VendorError(kind, 'postmark');
        expect(error.elsewhere, kind).toBe(
            kind !== 'rejected_recipient' && kind !== 'inline_without_html',
        );
        expect(error.perhapsTaken, kind).toBe(false);
        expect(error.unanswered, kind).toBeUndefined();
    }
    expect(new VendorError('provider_down', 'gmail', { status: 503 }).perhapsTaken).toBe(false);
});
