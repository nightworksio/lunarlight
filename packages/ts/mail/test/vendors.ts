// What this package's `vendors` entry answers for a case of `vectors/mail/vendors/`, whose shapes are
// written at the head of `crates/lunarlight-mail/tests/vectors.rs`.

import { IdempotencyKey, headerIn } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { wholeMilliseconds } from '@nightworksio/lunarlight-units';

import { type Fields, fields, headerPlaces, list, optional, text } from '../../tools/vectors.ts';
import { Api, type Extras, type Provider, VendorError } from '../src/vendors.ts';
import { letter } from './answer.ts';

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

/** The request a `vendors/request/` case asks for. */
export function vendorRequest(input: Fields): unknown {
    const given = fields(input, [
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
        'message',
        'tags',
        'metadata',
        'idempotency_key',
    ]);
    const message = letter(fields(given['message']));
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
    const key = optional(given['idempotency_key']);
    const extras: Extras = {
        tags: list(given['tags']).map(text),
        metadata: list(given['metadata']).map((pair): [string, string] => {
            const [name, value] = list(pair);
            return [text(name), text(value)];
        }),
        ...(key === undefined ? {} : { idempotencyKey: IdempotencyKey.new(key) }),
    };
    const request = asked.request(message, extras);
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

/** What a `vendors/answer/` case's answer reads as. */
export function vendorAnswer(input: Fields): unknown {
    const { provider, status, headers, body } = fields(input, [
        'provider',
        'status',
        'headers',
        'body',
    ]);
    const sent = api(provider).read({
        status: Number(status),
        headers: list(headers).map((pair): [string, string] => {
            const [name, value] = list(pair);
            return [text(name), text(value)];
        }),
        body: body === null ? null : text(body),
    });
    return { id: sent.id ?? null };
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
