// A provider's answer, read as the message sent or as the refusal it names, as the Rust crate's
// `vendors` module reads it. What is read of a body is the provider's id for the message or its own
// code for the refusal, and the rest only as an excerpt with every credential withheld: a
// provider's message may repeat an address, a header or a key it was sent.

import { thrownAs, utf8 } from '@nightworksio/lunarlight-shared';
import {
    CallError,
    type HttpResponse,
    headerOf,
    jsonBodyOf,
    rateLimited,
    retryAfterOf,
    succeeded,
} from '@nightworksio/lunarlight-http';
import {
    type Json,
    JsonNumber,
    JsonObject,
    Limits,
    parseObject,
} from '@nightworksio/lunarlight-json';

import { type Provider, VendorError, type VendorKind } from './error.ts';
import { GOOGLE, type Meaning } from './google.ts';

/**
 * The most bytes of an answer that are read, which a request asks its client to read at most: an id
 * or a refusal is a few hundred bytes, and a longer one is read as one with nothing in it.
 */
export const MOST_ANSWER_BYTES: number = 64 * 1024;
/** How deep an answer is read: an id is a member of the top object, and a code one object below. */
const MOST_DEPTH = 8;
/** The most bytes of a provider's id for a message that is kept. */
export const MOST_ID = 256;
/** The most bytes of a provider's code for a refusal that is kept. */
export const MOST_CODE = 64;
/** The status Mailgun answers where a domain sends to more recipients than its rate allows. */
const MAILGUN_LIMITED = 420;
/**
 * The longest name of an error of AWS's that is kept, as the Rust crate `aws`'s protocol keeps one:
 * its message may quote the request's session token, so a name is letters and digits alone.
 */
export const AWS_MOST_ERROR_NAME = 64;
/** The most bytes of a refusal of AWS's that are read for its error's name. */
export const AWS_MOST_ERROR_BYTES: number = 64 * 1024;
/** How deep a refusal of AWS's is read for its error's name, a member of its top object. */
export const AWS_MOST_ERROR_DEPTH = 8;
/** The names of AWS's errors that say it was too busy, so that the request may pass later. */
export const AWS_THROTTLED: readonly string[] = [
    'Throttling',
    'ThrottlingException',
    'ThrottledException',
    'RequestThrottledException',
    'TooManyRequestsException',
    'ProvisionedThroughputExceededException',
    'TransactionInProgressException',
    'RequestLimitExceeded',
    'BandwidthLimitExceeded',
    'LimitExceededException',
    'RequestThrottled',
    'SlowDown',
    'PriorRequestNotComplete',
    'EC2ThrottledException',
    'KmsThrottled',
];

/** A message a provider took: the provider, and its id for the message where it gave one that is kept. */
export interface Sent {
    /** The provider that took it. */
    readonly provider: Provider;
    /**
     * The provider's id for the message, at most {@link MOST_ID} bytes of printable ASCII, where it
     * gave one: Microsoft Graph gives none, and an id that is not such text is dropped.
     */
    readonly id: string | undefined;
    /**
     * The thread of the sender's mailbox the provider filed the message in, kept as `id` is, where
     * it gave one: Gmail's `threadId`, which a reply is sent into with `Extras.thread`. No other
     * provider gives one.
     */
    readonly thread?: string;
}

/**
 * What `response` from `provider` says: the message sent, or a {@link VendorError} with the status,
 * the provider's own code, the wait its `Retry-After` asks for and an excerpt of what it said.
 */
export function read(provider: Provider, response: HttpResponse): Sent {
    const document = documentOf(response, MOST_ANSWER_BYTES);
    if (succeeded(response)) {
        const id = provider === 'graph' ? undefined : identified(provider, document);
        const thread = provider === 'gmail' ? member(document, ['threadId']) : undefined;
        return {
            provider,
            id,
            ...(thread !== undefined && keptId(thread) ? { thread } : {}),
        };
    }
    throw refusal(provider, document, response, false);
}

/**
 * The refusal `response` from `provider` names, a status other than `2xx`, `document` its body
 * where it is a JSON object: its kind, with the status, the provider's own code, the wait its
 * `Retry-After` asks for and an excerpt of what it said, `readBack` where it says so.
 */
export function refusal(
    provider: Provider,
    document: JsonObject | undefined,
    response: HttpResponse,
    readBack: boolean,
): VendorError {
    const code = coded(provider, document, response);
    const kind = classified(provider, response, code);
    let said: string | undefined;
    try {
        jsonBodyOf(response);
    } catch (error) {
        // A refusal is never JSON a call reads, so its body is quoted as the excerpt.
        said = thrownAs(error, CallError).answered;
    }
    const wait =
        kind === 'rate_limited' || kind === 'provider_down' || kind === 'transient'
            ? retryAfterOf(response)
            : undefined;
    return new VendorError(kind, provider, {
        status: response.status,
        ...(code === undefined ? {} : { code }),
        ...(wait === undefined ? {} : { retryAfter: wait }),
        ...(said === undefined ? {} : { answered: said }),
        ...(readBack ? { readBack } : {}),
    });
}

/**
 * The body of `response`, read as {@link objectOf} reads one within `most` bytes: one past the
 * bound is read as no object, by the limits it is read within.
 */
export function documentOf(response: HttpResponse, most: number): JsonObject | undefined {
    const body = typeof response.body === 'string' ? utf8(response.body) : response.body;
    return body === null ? undefined : objectOf(body, most);
}

/**
 * `body`, read as one JSON object of at most `most` bytes in which no member is named twice, where
 * it is one: a member named twice is read as the first by some readers and the last by others.
 */
function objectOf(body: Uint8Array, most: number): JsonObject | undefined {
    try {
        const limits = new Limits().bytes(most).depth(MOST_DEPTH);
        // An object, which `parseObject` reads alone, is read as a `JsonObject`.
        return parseObject(body, limits).value() as JsonObject;
    } catch {
        return undefined;
    }
}

/**
 * The text at `path` of `object`, where there is one: each step a member of an object by its name,
 * or an element of an array by its index.
 */
function member(
    object: JsonObject | undefined,
    path: readonly (string | number)[],
): string | undefined {
    let value: Json | undefined = object;
    for (const step of path) {
        if (typeof step === 'number') {
            value = Array.isArray(value) ? (value as readonly Json[])[step] : undefined;
        } else {
            value = value instanceof JsonObject ? value.member(step) : undefined;
        }
    }
    return typeof value === 'string' ? value : undefined;
}

/** The member a provider's success names the message's id by, where it is not `id`. */
const ID_NAMES: Partial<Readonly<Record<Provider, string>>> = {
    postmark: 'MessageID',
    ses: 'MessageId',
};

/** The provider's id for the message a success names, where it is kept. */
function identified(provider: Provider, document: JsonObject | undefined): string | undefined {
    const name = ID_NAMES[provider] ?? 'id';
    const id = member(document, [name]);
    return id !== undefined && keptId(id) ? id : undefined;
}

/**
 * Whether `id` is a provider's id that is kept: at most {@link MOST_ID} bytes of printable ASCII,
 * none of them a space, which a log line and a header carry as it is.
 */
export function keptId(id: string): boolean {
    return id.length <= MOST_ID && /^[!-~]+$/u.test(id);
}

/**
 * The provider's own code for the refusal, where it names one that is kept: Postmark's numeric
 * `ErrorCode`, Resend's `name`, Microsoft Graph's error's `code`, Gmail's the `reason` of the first
 * of its error's `errors`, and Amazon SES's as {@link awsErrorName} reads it.
 */
function coded(
    provider: Provider,
    document: JsonObject | undefined,
    response: HttpResponse,
): string | undefined {
    let named: string | undefined;
    switch (provider) {
        case 'postmark': {
            const number = document?.member('ErrorCode');
            named =
                number instanceof JsonNumber && /^\d+$/u.test(number.written)
                    ? number.written
                    : undefined;
            break;
        }
        case 'resend':
            named = member(document, ['name']);
            break;
        case 'graph':
            named = member(document, ['error', 'code']);
            break;
        case 'gmail':
            named = member(document, ['error', 'errors', 0, 'reason']);
            break;
        case 'ses':
            return awsErrorName(response);
        // Mailgun names no code of its own.
    }
    return named !== undefined && /^\w+$/u.test(named) && named.length <= MOST_CODE
        ? named
        : undefined;
}

/**
 * The name of the error a refusal of AWS's names, where it is one that is kept, as the Rust crate
 * `aws`'s protocol reads it: its `X-Amzn-ErrorType` where it has one, else its body's `__type`, else
 * its `code`, the body read where it is one JSON object of at most {@link AWS_MOST_ERROR_BYTES}
 * bytes and {@link AWS_MOST_ERROR_DEPTH} levels that names no member twice. It is cut before a `:`
 * and after a `#`, and kept where it is ASCII letters and digits alone, from 1 to
 * {@link AWS_MOST_ERROR_NAME} bytes. A header that names nothing is not passed over for the body.
 */
export function awsErrorName(response: HttpResponse): string | undefined {
    const written = headerOf(response, 'x-amzn-errortype') ?? awsBodyName(response);
    const name = written?.split(':')[0]?.split('#').pop();
    return name !== undefined && name.length <= AWS_MOST_ERROR_NAME && /^[A-Za-z0-9]+$/u.test(name)
        ? name
        : undefined;
}

/** What the body of a refusal of AWS's names its error, before it is cut and held to the rule. */
function awsBodyName(response: HttpResponse): string | undefined {
    const body = typeof response.body === 'string' ? utf8(response.body) : response.body;
    if (body === null) {
        return undefined;
    }
    let document: JsonObject;
    try {
        const limits = new Limits().bytes(AWS_MOST_ERROR_BYTES).depth(AWS_MOST_ERROR_DEPTH);
        // An object, which `parseObject` reads alone, is read as a `JsonObject`.
        document = parseObject(body, limits).value() as JsonObject;
    } catch {
        return undefined;
    }
    return member(document, ['__type']) ?? member(document, ['code']);
}

/**
 * The kinds a provider's code names apart from its status, by the provider and the code: a `Map`, so
 * that no code reads a property every object has.
 */
const NAMED: ReadonlyMap<string, VendorKind> = new Map([
    ['postmark 406', 'rejected_recipient'],
    ['postmark 10', 'auth_failed'],
    ['postmark 1480', 'auth_failed'],
    ['graph ErrorInvalidRecipients', 'rejected_recipient'],
    ['graph ErrorMessageSizeExceeded', 'too_large'],
    ['ses AccessDeniedException', 'auth_failed'],
    ['ses ExpiredTokenException', 'auth_failed'],
    ['ses IncompleteSignature', 'auth_failed'],
    ['ses InvalidSignatureException', 'auth_failed'],
    ['ses MissingAuthenticationTokenException', 'auth_failed'],
    ['ses NotAuthorized', 'auth_failed'],
    ['ses UnrecognizedClientException', 'auth_failed'],
    ['resend concurrent_idempotent_requests', 'transient'],
]);

/**
 * The kind a refusal of Gmail's is where Google's word for it means that: a quota spent is refused,
 * as no wait of moments cures it.
 */
const GMAIL: Readonly<Record<Meaning, VendorKind>> = {
    quota: 'refused',
    unauthorized: 'auth_failed',
    rate_limited: 'rate_limited',
    overloaded: 'provider_down',
    failed: 'provider_down',
};

/**
 * The kind of refusal `response` is, by the provider's `code` where it says one, or else by its
 * status and headers: a `403` that asks for a wait is a rate limit, and not a credential refused.
 */
function classified(
    provider: Provider,
    response: HttpResponse,
    code: string | undefined,
): VendorKind {
    const { status } = response;
    if (provider === 'resend' && code === 'validation_error' && status === 403) {
        return 'refused';
    }
    // No code is named `undefined`, as \w alone is taken.
    const named = NAMED.get(`${provider} ${String(code)}`);
    if (named !== undefined) {
        return named;
    }
    if (provider === 'ses' && code !== undefined && AWS_THROTTLED.includes(code)) {
        return 'rate_limited';
    }
    const meaning = provider === 'gmail' ? GOOGLE.get(String(code)) : undefined;
    if (meaning !== undefined) {
        return GMAIL[meaning];
    }
    if (rateLimited(response) || (provider === 'mailgun' && status === MAILGUN_LIMITED)) {
        return 'rate_limited';
    }
    if (status === 401 || status === 403) {
        return 'auth_failed';
    }
    if (status === 408) {
        return 'transient';
    }
    if (status === 413) {
        return 'too_large';
    }
    return status >= 500 ? 'provider_down' : 'refused';
}
