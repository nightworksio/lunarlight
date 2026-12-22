// What this package's `vendors` entry answers for a case of `vectors/mail/vendors/`, whose shapes are
// written at the head of `crates/lunarlight-mail/tests/vectors.rs`.

import {
    HttpError,
    type HttpRequest,
    type HttpResponse,
    IdempotencyKey,
    type Unanswered,
    headerIn,
} from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { wholeMilliseconds } from '@nightworksio/lunarlight-units';

import { type Fields, fields, headerPlaces, list, optional, text } from '../../tools/vectors.ts';
import {
    Api,
    type Extras,
    type Next,
    type Provider,
    VendorError,
    Waiting,
    inTurn,
} from '../src/vendors.ts';
import { letter } from './answer.ts';

/** The {@link VendorError} `run` throws, where it throws one; any other error is thrown on. */
export function refused(run: () => unknown): VendorError {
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

/** The API of `provider`, with the credential, domain and user a case may name. */
function api(provider: unknown, credential?: string, domain?: string, user?: string): Api {
    const key = Secret.named('CREDENTIAL', credential ?? 'test-key');
    switch (text(provider) as Provider) {
        case 'postmark':
            return Api.postmark(key);
        case 'resend':
            return Api.resend(key);
        case 'mailgun':
            return Api.mailgun(domain ?? 'mg.example.org', key);
        case 'graph':
            return user === undefined ? Api.graphMe(key) : Api.graph(user, key);
        case 'gmail':
            return user === undefined ? Api.gmailMe(key) : Api.gmail(user, key);
        case 'ses':
            return Api.ses('https://email.us-east-1.amazonaws.com');
    }
}

/** The members of a case that set an API. */
const SETTINGS = [
    'provider',
    'credential',
    'base',
    'domain',
    'user',
    'agent',
    'most',
    'stream',
    'configuration_set',
    'require_tls',
    'tracking',
] as const;

/** The members of a case that write the message and what is sent beside it. */
const LETTER = ['message', 'tags', 'metadata', 'idempotency_key', 'thread'] as const;

/** The API `given` sets, with every option it names. */
function configured(given: Fields): Api {
    let asked = api(
        given['provider'],
        optional(given['credential']),
        optional(given['domain']),
        optional(given['user']),
    );
    const base = optional(given['base']);
    if (base !== undefined) {
        asked = asked.at(base);
    }
    const agent = optional(given['agent']);
    if (agent !== undefined) {
        asked = asked.identified(agent);
    }
    if (typeof given['most'] === 'number') {
        asked = asked.most(given['most']);
    }
    const stream = optional(given['stream']);
    if (stream !== undefined) {
        asked = asked.stream(stream);
    }
    const set = optional(given['configuration_set']);
    if (set !== undefined) {
        asked = asked.configurationSet(set);
    }
    if (given['require_tls'] === true) {
        asked = asked.requiringTls();
    }
    if (typeof given['tracking'] === 'boolean') {
        asked = asked.tracking(given['tracking']);
    }
    return asked;
}

/** What `given` sends beside its message. */
function extrasOf(given: Fields): Extras {
    const key = optional(given['idempotency_key']);
    const thread = optional(given['thread']);
    return {
        tags: list(given['tags']).map(text),
        metadata: list(given['metadata']).map((pair): [string, string] => {
            const [name, value] = list(pair);
            return [text(name), text(value)];
        }),
        ...(key === undefined ? {} : { idempotencyKey: IdempotencyKey.new(key) }),
        ...(thread === undefined ? {} : { thread }),
    };
}

/** The request a `vendors/request/` case asks for. */
export function vendorRequest(input: Fields): unknown {
    const given = fields(input, [...SETTINGS, ...LETTER]);
    const message = letter(fields(given['message']));
    return written(configured(given).request(message, extrasOf(given)));
}

/** The request a `vendors/message-id/request/` case asks for. */
export function vendorMessageIdRequest(input: Fields): unknown {
    const given = fields(input, [...SETTINGS, 'id']);
    return written(configured(given).messageIdRequest(text(given['id'])));
}

/** What a `vendors/message-id/answer/` case's answer reads as: the id it names, or none. */
export function vendorMessageIdAnswer(input: Fields): unknown {
    const { provider, most, status, headers, body } = fields(input, [
        'provider',
        'most',
        'status',
        'headers',
        'body',
    ]);
    const id = configured({ provider, most }).readMessageId(responseOf({ status, headers, body }));
    return { message_id: id === undefined ? null : id.toString() };
}

/** `request` as a vector expects it. */
function written(request: HttpRequest): unknown {
    const body = typeof request.body === 'string' ? request.body : '';
    return {
        method: request.method,
        url: request.url.expose(),
        headers: request.headers.map(([name, value]) => `${name}: ${value.expose()}`),
        body:
            headerIn(request, 'content-type')?.expose() === 'application/json'
                ? (JSON.parse(body) as unknown)
                : body,
        repeatable: request.repeatable === true,
    };
}

/** A provider's answer as a case writes it. */
function responseOf(given: Fields): HttpResponse {
    const { status, headers, body } = fields(given, ['status', 'headers', 'body']);
    return {
        status: Number(status),
        headers: list(headers).map((pair): [string, string] => {
            const [name, value] = list(pair);
            return [text(name), text(value)];
        }),
        body: body === null ? null : text(body),
    };
}

/** The account a client gives of a request to `url` that went unanswered as `how` says. */
const silent = (how: Unanswered, url: HttpRequest['url']): HttpError =>
    new HttpError(how, url, 'nothing answered');

/** What came of a `vendors/turn/` case's turn, carried out with its answers in order. */
export function vendorTurn(input: Fields): unknown {
    const given = fields(input, [...LETTER, 'apis', 'answers', 'at_most_once']);
    const apis = list(given['apis']).map((setting) => configured(fields(setting, SETTINGS)));
    const answers = [...list(given['answers'])].map((came) => fields(came));
    const asked: string[] = [];
    let next: Next = inTurn(apis, letter(fields(given['message'])), extrasOf(given), {
        atMostOnce: given['at_most_once'] === true,
    });
    while (next instanceof Waiting) {
        asked.push(next.request.url.expose());
        const came = answers.shift();
        if (came === undefined) {
            throw new TypeError('no answer for a request');
        }
        const unanswered = optional(came['unanswered']);
        next =
            unanswered === undefined
                ? next.answered(responseOf(came))
                : next.unanswered(silent(unanswered as Unanswered, next.request.url));
    }
    if (answers.length > 0) {
        throw new TypeError('an answer is left over');
    }
    const { sent } = next;
    return {
        asked,
        sent: sent === undefined ? null : { provider: sent.provider, id: sent.id ?? null },
        refusals: next.refusals.map((refused) => ({
            error: refused.kind,
            provider: refused.provider,
            ...places(refused),
            ...(refused.unanswered === undefined ? {} : { unanswered: refused.unanswered }),
        })),
        perhaps_sent: next.perhapsSent,
    };
}

/** What a `vendors/answer/` case's answer reads as. */
export function vendorAnswer(input: Fields): unknown {
    const { provider, status, headers, body } = fields(input, [
        'provider',
        'status',
        'headers',
        'body',
    ]);
    const sent = api(provider).read(responseOf({ status, headers, body }));
    return { id: sent.id ?? null, ...(sent.thread === undefined ? {} : { thread: sent.thread }) };
}

/**
 * The places a provider's refusal names beside its kind, as a vector expects them, and the byte of
 * a header that cannot be written as one, as `http`'s vectors write one.
 */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    if (!(error instanceof VendorError)) {
        return headerPlaces(error);
    }
    const { status, code, retryAfter, sizes } = error.answered;
    return {
        ...(status === undefined ? {} : { status }),
        ...(code === undefined ? {} : { code }),
        ...(retryAfter === undefined ? {} : { wait_ms: wholeMilliseconds(retryAfter) }),
        ...(sizes === undefined ? {} : { count: sizes[0], most: sizes[1] }),
    };
}
