// A provider's API at its base, and the request it writes for one message, as the Rust crate's
// `vendors` module writes it.

import {
    base64,
    byteLength,
    holdsControl,
    lower,
    trimmedEnd,
    utf8,
} from '@nightworksio/lunarlight-bytes';
import {
    Authorization,
    Base,
    Credential,
    type HttpRequest,
    type HttpResponse,
    type IdempotencyKey,
    JSON_TYPE,
    httpRequest,
    idempotent,
    isSegmentValue,
    percentEncode,
} from '@nightworksio/lunarlight-http';
import { NewValue } from '@nightworksio/lunarlight-json';
import { inspectedAs, Secret, SecretText } from '@nightworksio/lunarlight-secret';

import type { Mailbox } from '../address.ts';
import type { Attachment } from '../attachment.ts';
import { isHostName } from '../characters.ts';
import type { MailError } from '../error.ts';
import { type Message, type Parts, type Written, partsOf } from '../message.ts';
import type { MessageId } from '../address.ts';
import { MOST_ANSWER_BYTES, type Sent, keptId, read, readMessageId } from './answer.ts';
import { type Provider, VendorError } from './error.ts';

/** Postmark's API. */
export const POSTMARK_API = 'https://api.postmarkapp.com';
/** Resend's API. */
export const RESEND_API = 'https://api.resend.com';
/** Mailgun's API for a domain made in its US region. */
export const MAILGUN_API = 'https://api.mailgun.net';
/** Mailgun's API for a domain made in its EU region. */
export const MAILGUN_EU_API = 'https://api.eu.mailgun.net';
/** Mailgun's API for a domain made in its AU region. */
export const MAILGUN_AU_API = 'https://api.au.mailgun.net';
/** Microsoft Graph in Microsoft's public cloud. */
export const GRAPH_API = 'https://graph.microsoft.com';
/** Gmail's API: the `rootUrl` of Gmail's discovery document. */
export const GMAIL_API = 'https://gmail.googleapis.com';
/** What Amazon SES's endpoint in a region starts with, such as `https://email.eu-west-1.amazonaws.com`. */
export const SES_ENDPOINT = 'email';
/** The service an Amazon SES request is signed for with AWS Signature Version 4. */
export const SES_SERVICE = 'ses';

/** The most bytes of a request Postmark takes: 10 MB. */
export const MOST_POSTMARK_BYTES = 10_000_000;
/** The most recipients of one message Postmark takes, `To`, `Cc` and `Bcc` together. */
export const MOST_POSTMARK_RECIPIENTS = 50;
/** The most tags of one message Postmark takes: its `Tag` is one string. */
export const MOST_POSTMARK_TAGS = 1;
/** The most characters of Postmark's `Tag`. */
export const MOST_POSTMARK_TAG = 1000;
/** The most metadata entries of one message Postmark takes. */
export const MOST_POSTMARK_METADATA = 10;
/** The most characters of the key of a Postmark metadata entry. */
export const MOST_POSTMARK_KEY = 20;
/** The most characters of the value of a Postmark metadata entry. */
export const MOST_POSTMARK_VALUE = 80;
/** The most bytes of a request Resend takes: 40 MB. */
export const MOST_RESEND_BYTES = 40_000_000;
/** The most addresses of one message's `to` Resend takes. */
export const MOST_RESEND_TO = 50;
/** The most characters of the name and of the value of a Resend tag and of an Amazon SES message tag. */
export const MOST_NAMED_TAG = 256;
/** The most bytes of a message Mailgun takes: 25 MB. */
export const MOST_MAILGUN_BYTES = 25_000_000;
/** The most tags of one message Mailgun takes. */
export const MOST_MAILGUN_TAGS = 3;
/** The most bytes of a Mailgun tag, which is ASCII. */
export const MOST_MAILGUN_TAG = 128;
/** The most bytes of the options a Mailgun request sends, each counted by its name and its value. */
export const MOST_MAILGUN_OPTIONS: number = 16 * 1024;
/** The most bytes of a message sent through Microsoft Graph in one request: under 3 MB. */
export const MOST_GRAPH_BYTES = 3_000_000;
/** The most bytes of a message Gmail takes as an upload, 35 MiB: the `maxSize` of its upload. */
export const MOST_GMAIL_BYTES = 36_700_160;
/** The most bytes of a message Amazon SES takes: 40 MB once in base64. */
export const MOST_SES_BYTES = 30_000_000;
/** The most recipients of one message Amazon SES takes, `To`, `Cc` and `Bcc` together. */
export const MOST_SES_RECIPIENTS = 50;

/**
 * The delimiter of the form a message is sent to Mailgun in, and of the upload it is sent to Gmail
 * in with a thread. Every part of the form starts a line, and no line may be read as the delimiter.
 * It holds `=_`, which no quoted-printable body and no base64 holds, and no boundary of a message's
 * own starts with this one. It holds `:`, which no address holds: a local part is a dot-atom of
 * RFC 5322's `atext`, never the quoted form, so no recipient's line starts with `--` and this
 * either. A tag or a metadata value may hold anything printable, so one that starts with `--` or
 * holds this is refused, and so is a thread that holds it; and so is a message that holds it, which
 * a field of the caller's own, its name or its value, may: a field named `--=_form` with nothing in
 * it is a line that is the delimiter.
 */
export const FORM_BOUNDARY = '=_form:';

/**
 * Whether `value`, written at the start of a line of the form, could be read as the form's
 * boundary: where it starts with `--` at all, or holds the boundary anywhere, since a reader that
 * is lax about where a boundary may stand would find it there too.
 */
function bounding(value: string): boolean {
    return value.startsWith('--') || value.includes(FORM_BOUNDARY);
}

/** What a request carries beside the message, where its provider takes it. */
export interface Extras {
    /** Labels the provider counts the message under: Postmark's one `Tag`, Mailgun's `o:tag`. */
    readonly tags?: readonly string[];
    /**
     * Data the provider keeps with the message, each a key and a value: Postmark's `Metadata`,
     * Resend's `tags`, Mailgun's `v:` variables and Amazon SES's `EmailTags`.
     */
    readonly metadata?: readonly (readonly [string, string])[];
    /** The key Resend sends a message it receives twice under once. */
    readonly idempotencyKey?: IdempotencyKey;
    /**
     * The thread of the sender's mailbox the message goes into, the {@link Sent.thread} of a message
     * sent before: Gmail's `threadId`, which adds the message to the thread only where it also
     * answers one of the thread's, in its `In-Reply-To` and `References` fields, and has the same
     * subject. A thread that is not at most `MOST_ID` bytes of printable ASCII, or that holds
     * {@link FORM_BOUNDARY}, is refused as `bad_thread`.
     */
    readonly thread?: string;
}

/** What the caller sets of an API, beside its provider. */
interface Common {
    readonly provider: Provider;
    readonly base: string;
    /**
     * The header every request carries the credential in, and its value, written when the
     * credential is given, so that one it cannot carry is refused there and never sent without.
     */
    readonly credential: readonly [string, SecretText] | undefined;
    readonly user: string | undefined;
    readonly agent: string | undefined;
    readonly most: number;
    readonly stream: string | undefined;
    readonly configurationSet: string | undefined;
    readonly requireTls: boolean;
    readonly tracking: boolean | undefined;
}

/** Mailgun's settings, which name the domain it sends as. */
interface Mailgun extends Common {
    readonly provider: 'mailgun';
    readonly domain: string;
}

/** The settings of an API: Mailgun's, or another provider's, which names no domain. */
type Settings = Mailgun | (Common & { readonly provider: Exclude<Provider, 'mailgun'> });

/**
 * A provider's API at its base, with the credential its requests carry and what the caller sets
 * for every message it sends. Each method answers a new API and leaves this one as it was. Its JSON
 * and what Node's inspector prints show no credential: each is a `Secret`.
 */
export class Api {
    readonly #settings: Settings;

    private constructor(settings: Settings) {
        this.#settings = settings;
    }

    static #named(
        provider: Exclude<Provider, 'mailgun'>,
        base: string,
        credential: readonly [string, SecretText] | undefined,
        most: number,
    ): Api {
        return new Api(Api.#common(provider, base, credential, most));
    }

    /** What every provider's API starts from: its base and credential, and nothing the caller sets. */
    static #common<P extends Provider>(
        provider: P,
        base: string,
        credential: readonly [string, SecretText] | undefined,
        most: number,
    ): Common & { readonly provider: P } {
        return {
            provider,
            base,
            credential,
            user: undefined,
            agent: undefined,
            most,
            stream: undefined,
            configurationSet: undefined,
            requireTls: false,
            tracking: undefined,
        };
    }

    /**
     * Postmark's Email API at {@link POSTMARK_API}, sending through the server whose token is
     * `token`. It throws a `bad_credentials` {@link VendorError} where `token` is no `Credential` a
     * header carries as it is written.
     */
    static postmark(token: Secret): Api {
        return Api.#named(
            'postmark',
            POSTMARK_API,
            ['X-Postmark-Server-Token', carried(token, 'postmark').value()],
            MOST_POSTMARK_BYTES,
        );
    }

    /**
     * Resend's API at {@link RESEND_API}, sending with the API key `key`. Resend refuses a request
     * that names no `User-Agent`, so a caller whose client sends none says who it is with
     * {@link Api.identified}. It throws a `bad_credentials` {@link VendorError} where `key` is no
     * `Credential` a header carries as it is written.
     */
    static resend(key: Secret): Api {
        return Api.#named('resend', RESEND_API, bearer(carried(key, 'resend')), MOST_RESEND_BYTES);
    }

    /**
     * Mailgun's API at {@link MAILGUN_API}, sending as `domain` with the API key `key`; a domain made
     * in another region is reached at its base with {@link Api.at}. It throws a `bad_domain`
     * {@link VendorError} where `domain` is not a host name, and a `bad_credentials` one where `key`
     * holds a control character, which HTTP Basic cannot carry.
     */
    static mailgun(domain: string, key: Secret): Api {
        if (!isHostName(domain)) {
            throw new VendorError('bad_domain', 'mailgun');
        }
        // Mailgun's user is `api` and its password the key.
        const basic = Authorization.basicHeader('api', key);
        if (basic === undefined) {
            throw new VendorError('bad_credentials', 'mailgun');
        }
        const common = Api.#common(
            'mailgun',
            MAILGUN_API,
            ['Authorization', basic],
            MOST_MAILGUN_BYTES,
        );
        return new Api({ ...common, domain });
    }

    /**
     * Microsoft Graph at {@link GRAPH_API}, sending from the mailbox of `user`, its id or its user
     * principal name, with an app's access token `token` granted `Mail.Send`. It throws a
     * `bad_user` {@link VendorError} where `user` is empty, `.` or `..`, which no path segment
     * names, and a `bad_credentials` one as {@link Api.graphMe} does.
     */
    static graph(user: string, token: Secret): Api {
        if (!isSegmentValue(user)) {
            throw new VendorError('bad_user', 'graph');
        }
        return new Api({ ...Api.graphMe(token).#settings, user });
    }

    /**
     * Microsoft Graph at {@link GRAPH_API}, sending from the mailbox of the user who signed in,
     * `/me`. It throws a `bad_credentials` {@link VendorError} where `token` is no `Credential` a
     * header carries as it is written.
     */
    static graphMe(token: Secret): Api {
        return Api.#named('graph', GRAPH_API, bearer(carried(token, 'graph')), MOST_GRAPH_BYTES);
    }

    /**
     * Gmail at {@link GMAIL_API}, sending from the mailbox of `user`, its address, with an access
     * token `token` for that user granted a scope `users.messages.send` takes, such as
     * `https://www.googleapis.com/auth/gmail.send`. It throws a `bad_user` {@link VendorError}
     * where `user` is empty, `.` or `..`, which no path segment names, and a `bad_credentials` one
     * as {@link Api.gmailMe} does.
     */
    static gmail(user: string, token: Secret): Api {
        if (!isSegmentValue(user)) {
            throw new VendorError('bad_user', 'gmail');
        }
        return new Api({ ...Api.gmailMe(token).#settings, user });
    }

    /**
     * Gmail at {@link GMAIL_API}, sending from the mailbox of the user the access token `token` is
     * for, which Gmail names `me`. It throws a `bad_credentials` {@link VendorError} where `token`
     * is no `Credential` a header carries as it is written.
     */
    static gmailMe(token: Secret): Api {
        return Api.#named('gmail', GMAIL_API, bearer(carried(token, 'gmail')), MOST_GMAIL_BYTES);
    }

    /**
     * Amazon SES's API version 2 at `base`, the endpoint of a region. Its requests carry no
     * credential: the caller signs each for {@link SES_SERVICE} before it sends it. It throws a
     * `bad_url` {@link VendorError} as {@link Api.at} does.
     */
    static ses(base: string): Api {
        // The base is held to what `at` takes.
        return Api.#named('ses', base, undefined, MOST_SES_BYTES).at(base);
    }

    /**
     * The same API at `base`: another region, another cloud, or a server on this machine that
     * stands in for the provider in a test. It throws a `bad_url` {@link VendorError} where `base`
     * is not `https`, or plain `http` to this machine, or has a query, a fragment or a login.
     */
    at(base: string): Api {
        let read: Base;
        try {
            read = Base.new(base, 'loopback');
        } catch {
            throw new VendorError('bad_url', this.#settings.provider);
        }
        return new Api({ ...this.#settings, base: trimmedEnd(read.asStr(), '/') });
    }

    /**
     * The same, each request saying it is sent by `agent` in its `User-Agent`. An agent that cannot
     * be written as one header makes each request http's `HeaderError` where it is made.
     */
    identified(agent: string): Api {
        return new Api({ ...this.#settings, agent });
    }

    /**
     * The same, refusing a message of more than `bytes`, in place of the provider's own bound: the
     * request's bytes for Postmark and Resend, and the message's own for the others.
     */
    most(bytes: number): Api {
        return new Api({ ...this.#settings, most: bytes });
    }

    /** The same, sending through Postmark's message stream `stream`. */
    stream(stream: string): Api {
        return new Api({ ...this.#settings, stream });
    }

    /** The same, sending each message through Amazon SES's configuration set `name`. */
    configurationSet(name: string): Api {
        return new Api({ ...this.#settings, configurationSet: name });
    }

    /** The same, Mailgun delivering each message over TLS alone, or not at all. */
    requiringTls(): Api {
        return new Api({ ...this.#settings, requireTls: true });
    }

    /**
     * The same, asking the provider to track each message's opens and clicks where `on`, and not to
     * where not, whatever its account says.
     */
    tracking(on: boolean): Api {
        return new Api({ ...this.#settings, tracking: on });
    }

    /** The provider. */
    get provider(): Provider {
        return this.#settings.provider;
    }

    /** The base its requests are sent below. */
    get base(): string {
        return this.#settings.base;
    }

    /**
     * The request sending `message` with `extras`. It throws a {@link VendorError} before anything
     * is written in base64: `ascii_only`, `too_many_recipients`, `blind_unwritten`,
     * `inline_without_html`, `too_large`, `bad_tag`, `bad_thread`, `holds_boundary` or
     * `unsupported`; and http's `HeaderError` where the agent it was {@link Api.identified} by
     * cannot be written as one header.
     */
    request(message: Message, extras: Extras = {}): HttpRequest {
        const settings = this.#settings;
        const parts = partsOf(message);
        const addresses = [
            parts.from.address,
            ...(parts.replyTo === undefined ? [] : [parts.replyTo.address]),
            ...parts.recipients.envelope(),
        ];
        // Mailgun alone says it takes an address beyond ASCII. Gmail's mail takes one and its SMTP
        // server offers SMTPUTF8, but its API asks for a message compliant with RFC 2822 and says
        // nothing of RFC 6532, so it is refused here, where the caller hears why.
        if (settings.provider !== 'mailgun' && addresses.some((address) => !address.isAscii)) {
            throw new VendorError('ascii_only', settings.provider);
        }
        unsupported(settings, extras);
        switch (settings.provider) {
            case 'postmark':
                return postmark(settings, parts, extras);
            case 'resend':
                return resend(settings, parts, extras);
            case 'mailgun':
                return mailgun(settings, message, extras);
            case 'graph':
                return graph(settings, message, parts);
            case 'gmail':
                return gmail(settings, message, parts, extras);
            case 'ses':
                return ses(settings, message, parts, extras);
        }
    }

    /**
     * What `response`, the answer to a request it wrote, says: the message sent, with the
     * provider's id for it where it gave one that is kept, or a {@link VendorError} that names why
     * not.
     */
    read(response: HttpResponse): Sent {
        return read(this.#settings.provider, response);
    }

    /**
     * The request asking Resend for the message it sent as `id`, the {@link Sent.id} its answer to
     * {@link Api.request} gave: its `GET /emails/{id}`, whose answer {@link Api.readMessageId}
     * reads. Resend writes each message's `Message-ID` field itself, so the `MessageId` a message
     * was written with is not the one its recipients hold, and the next message is threaded on the
     * one this asks for with `Message.inReplyTo`. A key made to send alone may not ask: Resend
     * refuses it as `restricted_api_key`. The answer repeats the message's HTML and text, so it is
     * read up to the bytes a message may be, {@link Api.most}, and `MOST_ANSWER_BYTES` more.
     *
     * It throws a `readBack` {@link VendorError}: `unsupported` where the provider is not Resend,
     * and `bad_id` where `id` is not one it gives: empty, `.` or `..`, longer than `MOST_ID` bytes,
     * or holding a byte that is not printable ASCII. Any other id is written into the path
     * percent-encoded. An agent that cannot be written as one header is http's `HeaderError`.
     */
    messageIdRequest(id: string): HttpRequest {
        const settings = this.#settings;
        if (settings.provider !== 'resend') {
            throw new VendorError('unsupported', settings.provider, { readBack: true });
        }
        if (!keptId(id) || !isSegmentValue(id)) {
            throw new VendorError('bad_id', settings.provider, { readBack: true });
        }
        return asked(
            settings,
            'GET',
            `/emails/${percentEncode(id)}`,
            undefined,
            mostReadBack(settings),
        );
    }

    /**
     * What `response`, the answer to a {@link Api.messageIdRequest}, says: the `Message-ID` field
     * Resend wrote into the message it sent, so the next message replies to it with
     * `Message.inReplyTo`, or `undefined` where the answer names none, its `message_id` `null` or
     * left out. It throws a `readBack` {@link VendorError}: `unsupported` where the provider is not
     * Resend, `bad_answer` where a success is no JSON object, is longer than is read, names a member
     * twice or has a `message_id` that is neither `null` nor a message id, and for any other status
     * the refusal {@link Api.read} names, such as `refused` for Resend's `not_found` and
     * `auth_failed` for its `restricted_api_key`.
     */
    readMessageId(response: HttpResponse): MessageId | undefined {
        return readMessageId(this.#settings.provider, mostReadBack(this.#settings), response);
    }

    /** The provider and its base, and no credential. */
    toJSON(): { readonly provider: Provider; readonly base: string } {
        return { provider: this.provider, base: this.base };
    }
}

inspectedAs(Api, 'Api', (one) => one.toJSON());

/** Whether every option `settings` holds and every extra is one its provider takes. */
function unsupported(settings: Settings, extras: Extras): void {
    const { provider, tracking } = settings;
    const asks: [boolean, boolean][] = [
        [(extras.tags ?? []).length > 0, provider === 'postmark' || provider === 'mailgun'],
        [(extras.metadata ?? []).length > 0, provider !== 'graph' && provider !== 'gmail'],
        [extras.idempotencyKey !== undefined, provider === 'resend'],
        [extras.thread !== undefined, provider === 'gmail'],
        [settings.stream !== undefined, provider === 'postmark'],
        [settings.configurationSet !== undefined, provider === 'ses'],
        [settings.requireTls, provider === 'mailgun'],
        // Microsoft Graph and Gmail track nothing, so tracking off is what they do already; Resend
        // tracks as its sending domain says, which no message changes.
        [
            tracking !== undefined,
            provider === 'graph' || provider === 'gmail'
                ? tracking === false
                : provider !== 'resend',
        ],
    ];
    if (asks.some(([asked, taken]) => asked && !taken)) {
        throw new VendorError('unsupported', provider);
    }
}

/**
 * `credential` checked as one a header carries as it is written, which `provider` takes it in: a
 * `bad_credentials` {@link VendorError} where it is not.
 */
function carried(credential: Secret, provider: Provider): Credential {
    try {
        return Credential.of(credential);
    } catch {
        // A credential is taken whole or refused with a `CredentialError`, and nothing else.
        throw new VendorError('bad_credentials', provider);
    }
}

/** `token` as the `Authorization` of a bearer token. */
function bearer(token: Credential): readonly [string, SecretText] {
    return ['Authorization', token.under('Bearer')];
}

/**
 * The `POST` of a body of the media type `kind` to `path` below the base, with the credential and
 * the agent every request carries. It is made through http's `httpRequest`, so an agent that
 * cannot be written as one header, which would end the header and add another, is a `HeaderError`.
 */
function post(settings: Settings, path: string, kind: string, body: string): HttpRequest {
    return asked(settings, 'POST', path, [kind, body], MOST_ANSWER_BYTES);
}

/**
 * The request of `method` to `path` below the base, with a body of a media type where it has one,
 * asking for JSON, with the credential and the agent every request carries, reading at most `most`
 * bytes of the answer.
 */
function asked(
    settings: Settings,
    method: string,
    path: string,
    sent: readonly [kind: string, body: string] | undefined,
    most: number,
): HttpRequest {
    const { credential, agent } = settings;
    return httpRequest({
        method,
        url: SecretText.of(`${settings.base}${path}`),
        headers: [
            ...(sent === undefined ? [] : [['Content-Type', SecretText.of(sent[0])] as const]),
            ['Accept', SecretText.of(JSON_TYPE)],
            ...(credential === undefined ? [] : [credential]),
            ...(agent === undefined ? [] : [['User-Agent', SecretText.of(agent)] as const]),
        ],
        ...(sent === undefined ? {} : { body: sent[1] }),
        mostBytes: most,
    });
}

/** The most bytes of an answer to a {@link Api.messageIdRequest} that are read. */
function mostReadBack(settings: Settings): number {
    return settings.most + MOST_ANSWER_BYTES;
}

/**
 * `mailbox` as a provider takes it in a list of addresses: its name, where it has one, as an
 * RFC 5322 quoted-string, so that a comma in it separates nothing. The string needs no escape and
 * cannot be closed early: {@link Mailbox.of} refuses a name that holds a quote, a backslash, `<`,
 * `>`, a control character or a line separator, so no name adds a recipient or changes the address
 * it stands before.
 */
function written(mailbox: Mailbox): string {
    return mailbox.name === undefined
        ? mailbox.address.toString()
        : `"${mailbox.name}" <${mailbox.address.toString()}>`;
}

/** The fields of the caller's own a message carries, after its threading fields where it replies. */
function fields(parts: Parts): (readonly [string, string])[] {
    const threaded: (readonly [string, string])[] = [];
    if (parts.inReplyTo !== undefined) {
        const references = [...parts.references, parts.inReplyTo].map(String).join(' ');
        threaded.push(['In-Reply-To', parts.inReplyTo.toString()], ['References', references]);
    }
    return [...threaded, ...parts.fields];
}

/** Whether `count` recipients are at most the `most` that `provider` takes. */
function counted(provider: Provider, count: number, most: number): void {
    if (count > most) {
        throw new VendorError('too_many_recipients', provider, { sizes: [count, most] });
    }
}

/** Whether a message shows each inline part it carries: it has HTML. */
function shown(provider: Provider, parts: Parts): void {
    if (
        parts.html === undefined &&
        parts.attachments.some((part) => part.contentId !== undefined)
    ) {
        throw new VendorError('inline_without_html', provider);
    }
}

/**
 * The body `write` writes, where it is at most the bytes `settings` allow. It is written first with
 * every attachment's content empty, and the length of each in base64 added to it, which is what the
 * content adds: a message over its bound is refused before its attachments are encoded.
 */
function within(
    settings: Settings,
    parts: Parts,
    write: (content: (part: Attachment) => string) => string,
): string {
    const length = parts.attachments.reduce(
        (sum, part) => sum + Math.ceil(part.content.length / 3) * 4,
        byteLength(write(() => '')),
    );
    if (length > settings.most) {
        throw new VendorError('too_large', settings.provider, { sizes: [length, settings.most] });
    }
    return write((part) => base64(part.content));
}

/** The message whole within the bound `settings` set, refused where it would be larger. */
function whole(settings: Settings, message: Message, parts: Parts): Written {
    shown(settings.provider, parts);
    try {
        return message.written(settings.most);
    } catch (error) {
        // Once its inline parts are shown, a message is refused for its length alone.
        const { sizes } = (error as MailError).context;
        throw new VendorError('too_large', settings.provider, { sizes });
    }
}

/** Whether `text` has no control character and at most `most` characters, one at least unless `empty`. */
function plain(text: string, most: number, empty: boolean): boolean {
    const characters = Array.from(text).length;
    return (empty || characters > 0) && characters <= most && !holdsControl(text);
}

/** Whether no key of `metadata` is given twice, in any case of ASCII where `anyCase`. */
function once(metadata: readonly (readonly [string, string])[], anyCase: boolean): boolean {
    const same = (one: string, other: string): boolean =>
        anyCase ? lower(one) === lower(other) : one === other;
    return metadata.every(
        ([key], at) => !metadata.slice(at + 1).some(([other]) => same(key, other)),
    );
}

/** Whether `text` is ASCII letters, digits, `_` and `-` alone. */
function worded(text: string): boolean {
    return /^[A-Za-z0-9_-]*$/u.test(text);
}

/** Whether the extras are what `provider`, Resend or Amazon SES, takes as tags of a name and a value. */
function namedTags(provider: Provider, metadata: readonly (readonly [string, string])[]): void {
    const taken = metadata.every(
        ([name, value]) =>
            name !== '' &&
            worded(name) &&
            worded(value) &&
            name.length <= MOST_NAMED_TAG &&
            value.length <= MOST_NAMED_TAG,
    );
    if (!(taken && once(metadata, false))) {
        throw new VendorError('bad_tag', provider);
    }
}

/** The request sending a message through Postmark's `POST /email`. */
function postmark(settings: Settings, parts: Parts, extras: Extras): HttpRequest {
    const { recipients } = parts;
    counted('postmark', recipients.envelope().length, MOST_POSTMARK_RECIPIENTS);
    shown('postmark', parts);
    const tags = extras.tags ?? [];
    const metadata = extras.metadata ?? [];
    const labelled =
        tags.length <= MOST_POSTMARK_TAGS &&
        tags.every((tag) => plain(tag, MOST_POSTMARK_TAG, false)) &&
        metadata.length <= MOST_POSTMARK_METADATA &&
        metadata.every(
            ([key, value]) =>
                plain(key, MOST_POSTMARK_KEY, false) && plain(value, MOST_POSTMARK_VALUE, true),
        ) &&
        once(metadata, true);
    if (!labelled) {
        throw new VendorError('bad_tag', 'postmark');
    }
    const listed = (mailboxes: readonly Mailbox[]): string => mailboxes.map(written).join(', ');
    const headers = fields(parts);
    const body = within(settings, parts, (content) => {
        const members: [string, NewValue][] = [
            ['From', NewValue.string(written(parts.from))],
            ['To', NewValue.string(listed(recipients.to))],
        ];
        if (recipients.cc.length > 0) {
            members.push(['Cc', NewValue.string(listed(recipients.cc))]);
        }
        if (recipients.bcc.length > 0) {
            members.push(['Bcc', NewValue.string(listed(recipients.bcc))]);
        }
        members.push(['Subject', NewValue.string(parts.subject)]);
        const [tag] = tags;
        if (tag !== undefined) {
            members.push(['Tag', NewValue.string(tag)]);
        }
        if (parts.html !== undefined) {
            members.push(['HtmlBody', NewValue.string(parts.html)]);
        }
        // Postmark takes either body alone; an empty text beside HTML is no body of its own.
        if (!(parts.text === '' && parts.html !== undefined)) {
            members.push(['TextBody', NewValue.string(parts.text)]);
        }
        if (parts.replyTo !== undefined) {
            members.push(['ReplyTo', NewValue.string(written(parts.replyTo))]);
        }
        if (headers.length > 0) {
            const pairs = headers.map(([name, value]) =>
                NewValue.object([
                    ['Name', NewValue.string(name)],
                    ['Value', NewValue.string(value)],
                ]),
            );
            members.push(['Headers', NewValue.array(pairs)]);
        }
        if (settings.tracking !== undefined) {
            members.push(
                ['TrackOpens', NewValue.bool(settings.tracking)],
                ['TrackLinks', NewValue.string(settings.tracking ? 'HtmlAndText' : 'None')],
            );
        }
        if (parts.attachments.length > 0) {
            const attached = parts.attachments.map((part) => {
                const described: [string, NewValue][] = [
                    ['Name', NewValue.string(part.filename)],
                    ['Content', NewValue.string(content(part))],
                    ['ContentType', NewValue.string(part.mediaType)],
                ];
                if (part.contentId !== undefined) {
                    described.push(['ContentID', NewValue.string(`cid:${part.contentId}`)]);
                }
                return NewValue.object(described);
            });
            members.push(['Attachments', NewValue.array(attached)]);
        }
        if (metadata.length > 0) {
            const entries = metadata.map(([key, value]): [string, NewValue] => [
                key,
                NewValue.string(value),
            ]);
            members.push(['Metadata', NewValue.object(entries)]);
        }
        if (settings.stream !== undefined) {
            members.push(['MessageStream', NewValue.string(settings.stream)]);
        }
        return NewValue.object(members).compact();
    });
    return post(settings, '/email', JSON_TYPE, body);
}

/** The request sending a message through Resend's `POST /emails`. */
function resend(settings: Settings, parts: Parts, extras: Extras): HttpRequest {
    const { recipients } = parts;
    counted('resend', recipients.to.length, MOST_RESEND_TO);
    shown('resend', parts);
    const metadata = extras.metadata ?? [];
    namedTags('resend', metadata);
    const listed = (mailboxes: readonly Mailbox[]): NewValue =>
        NewValue.strings(mailboxes.map(written));
    const headers = fields(parts);
    const body = within(settings, parts, (content) => {
        const members: [string, NewValue][] = [
            ['from', NewValue.string(written(parts.from))],
            ['to', listed(recipients.to)],
            ['subject', NewValue.string(parts.subject)],
        ];
        if (recipients.bcc.length > 0) {
            members.push(['bcc', listed(recipients.bcc)]);
        }
        if (recipients.cc.length > 0) {
            members.push(['cc', listed(recipients.cc)]);
        }
        if (parts.replyTo !== undefined) {
            members.push(['reply_to', NewValue.string(written(parts.replyTo))]);
        }
        if (parts.html !== undefined) {
            members.push(['html', NewValue.string(parts.html)]);
        }
        // Sent even where it is empty: Resend writes a text of its own from the HTML where none is
        // sent, which is not the message written.
        members.push(['text', NewValue.string(parts.text)]);
        if (headers.length > 0) {
            const pairs = headers.map(([name, value]): [string, NewValue] => [
                name,
                NewValue.string(value),
            ]);
            members.push(['headers', NewValue.object(pairs)]);
        }
        if (parts.attachments.length > 0) {
            const attached = parts.attachments.map((part) => {
                const described: [string, NewValue][] = [
                    ['filename', NewValue.string(part.filename)],
                    ['content', NewValue.string(content(part))],
                    ['content_type', NewValue.string(part.mediaType)],
                ];
                if (part.contentId !== undefined) {
                    described.push(['content_id', NewValue.string(part.contentId)]);
                }
                return NewValue.object(described);
            });
            members.push(['attachments', NewValue.array(attached)]);
        }
        if (metadata.length > 0) {
            const tags = metadata.map(([name, value]) =>
                NewValue.object([
                    ['name', NewValue.string(name)],
                    ['value', NewValue.string(value)],
                ]),
            );
            members.push(['tags', NewValue.array(tags)]);
        }
        return NewValue.object(members).compact();
    });
    const request = post(settings, '/emails', JSON_TYPE, body);
    return extras.idempotencyKey === undefined
        ? request
        : idempotent(request, extras.idempotencyKey);
}

/** The request sending a message through Mailgun's `POST /v3/{domain}/messages.mime`, as a form. */
function mailgun(settings: Mailgun, message: Message, extras: Extras): HttpRequest {
    const tags = extras.tags ?? [];
    const metadata = extras.metadata ?? [];
    const options: (readonly [string, string])[] = [
        ...tags.map((tag): [string, string] => ['o:tag', tag]),
        ...metadata.map(([key, value]): [string, string] => [`v:${key}`, value]),
    ];
    if (settings.tracking !== undefined) {
        const said = settings.tracking ? 'yes' : 'no';
        options.push(['o:tracking-clicks', said], ['o:tracking-opens', said]);
    }
    if (settings.requireTls) {
        options.push(['o:require-tls', 'yes']);
    }
    const labelled =
        tags.length <= MOST_MAILGUN_TAGS &&
        tags.every(
            (tag, at) =>
                tag.length >= 1 &&
                tag.length <= MOST_MAILGUN_TAG &&
                /^[ -~]*$/u.test(tag) &&
                !bounding(tag) &&
                !tags.slice(at + 1).some((other) => lower(other) === lower(tag)),
        ) &&
        metadata.every(
            ([key, value]) => key !== '' && worded(key) && !holdsControl(value) && !bounding(value),
        ) &&
        once(metadata, false) &&
        options.reduce((sum, [name, value]) => sum + byteLength(name) + byteLength(value), 0) <=
            MOST_MAILGUN_OPTIONS;
    if (!labelled) {
        throw new VendorError('bad_tag', 'mailgun');
    }
    const sent = whole(settings, message, partsOf(message));
    if (sent.text.includes(FORM_BOUNDARY)) {
        throw new VendorError('holds_boundary', 'mailgun');
    }
    const formFields = [
        ...sent.envelope.to.map((address): [string, string] => ['to', address.toString()]),
        ...options,
    ];
    const form =
        formFields
            .map(
                ([name, value]) =>
                    `--${FORM_BOUNDARY}\r\nContent-Disposition: form-data; name="${name}"\r\n\r\n${value}\r\n`,
            )
            .join('') +
        `--${FORM_BOUNDARY}\r\nContent-Disposition: form-data; name="message"; filename="message.mime"\r\n` +
        `Content-Type: message/rfc822\r\n\r\n${sent.text}\r\n--${FORM_BOUNDARY}--\r\n`;
    return post(
        settings,
        `/v3/${settings.domain}/messages.mime`,
        `multipart/form-data; boundary="${FORM_BOUNDARY}"`,
        form,
    );
}

/**
 * The request sending a message through Microsoft Graph's `sendMail`: the message whole in base64,
 * sent as `text/plain`. Graph reads the recipients from the message alone, so blind copies are sent
 * only where the message writes them in its `Bcc` field.
 */
function graph(settings: Settings, message: Message, parts: Parts): HttpRequest {
    const sent = blind(settings, message, parts);
    const path =
        settings.user === undefined
            ? '/v1.0/me/sendMail'
            : `/v1.0/users/${percentEncode(settings.user)}/sendMail`;
    return post(settings, path, 'text/plain', base64(utf8(sent.text)));
}

/**
 * The request sending a message through Gmail's `users.messages.send`, of its user or of `me`: the
 * message whole, sent as `message/rfc822`, with no base64. Without a thread it is a simple upload,
 * the message alone; with one it is a multipart upload, a `multipart/related` body of the message's
 * metadata, `{"threadId": …}` as JSON, and then the message, each part started by
 * {@link FORM_BOUNDARY}. Gmail sends to the recipients the message's `To`, `Cc` and `Bcc` fields
 * name, so blind copies are sent only where the message writes them in its `Bcc` field.
 */
function gmail(settings: Settings, message: Message, parts: Parts, extras: Extras): HttpRequest {
    const { thread } = extras;
    if (thread !== undefined && !(keptId(thread) && !thread.includes(FORM_BOUNDARY))) {
        throw new VendorError('bad_thread', 'gmail');
    }
    const sent = blind(settings, message, parts);
    const user = settings.user === undefined ? 'me' : percentEncode(settings.user);
    const path = `/upload/gmail/v1/users/${user}/messages/send`;
    if (thread === undefined) {
        return post(settings, `${path}?uploadType=media`, 'message/rfc822', sent.text);
    }
    if (sent.text.includes(FORM_BOUNDARY)) {
        throw new VendorError('holds_boundary', 'gmail');
    }
    const metadata = NewValue.object([['threadId', NewValue.string(thread)]]).compact();
    const upload =
        `--${FORM_BOUNDARY}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n${metadata}\r\n` +
        `--${FORM_BOUNDARY}\r\nContent-Type: message/rfc822\r\n\r\n${sent.text}\r\n--${FORM_BOUNDARY}--\r\n`;
    return post(
        settings,
        `${path}?uploadType=multipart`,
        `multipart/related; boundary="${FORM_BOUNDARY}"`,
        upload,
    );
}

/**
 * A message written whole for a provider that reads its recipients from its fields alone, where its
 * blind copies are among them: where it has any, its `Bcc` field writes them.
 */
function blind(settings: Settings, message: Message, parts: Parts): Written {
    if (parts.recipients.bcc.length > 0 && !parts.blind) {
        throw new VendorError('blind_unwritten', settings.provider);
    }
    return whole(settings, message, parts);
}

/** The request sending a message through Amazon SES's `SendEmail`, unsigned. */
function ses(settings: Settings, message: Message, parts: Parts, extras: Extras): HttpRequest {
    const { recipients } = parts;
    counted('ses', recipients.envelope().length, MOST_SES_RECIPIENTS);
    const metadata = extras.metadata ?? [];
    namedTags('ses', metadata);
    const sent = whole(settings, message, parts);
    const addresses = (mailboxes: readonly Mailbox[]): NewValue =>
        NewValue.strings(mailboxes.map((mailbox) => mailbox.address.toString()));
    const lists: [string, readonly Mailbox[]][] = [
        ['ToAddresses', recipients.to],
        ['CcAddresses', recipients.cc],
        ['BccAddresses', recipients.bcc],
    ];
    const destination = lists
        .filter(([, mailboxes]) => mailboxes.length > 0)
        .map(([name, mailboxes]): [string, NewValue] => [name, addresses(mailboxes)]);
    const members: [string, NewValue][] = [
        ['FromEmailAddress', NewValue.string(parts.from.address.toString())],
        ['Destination', NewValue.object(destination)],
        [
            'Content',
            NewValue.object([
                ['Raw', NewValue.object([['Data', NewValue.string(base64(utf8(sent.text)))]])],
            ]),
        ],
    ];
    if (settings.configurationSet !== undefined) {
        members.push(['ConfigurationSetName', NewValue.string(settings.configurationSet)]);
    }
    if (metadata.length > 0) {
        const tags = metadata.map(([name, value]) =>
            NewValue.object([
                ['Name', NewValue.string(name)],
                ['Value', NewValue.string(value)],
            ]),
        );
        members.push(['EmailTags', NewValue.array(tags)]);
    }
    if (settings.tracking !== undefined) {
        const said = NewValue.string(settings.tracking ? 'ENABLED' : 'DISABLED');
        members.push([
            'ConfigurationOverrides',
            NewValue.object([
                [
                    'Tracking',
                    NewValue.object([
                        ['ClickTrackingEnabled', said],
                        ['OpenTrackingEnabled', said],
                    ]),
                ],
            ]),
        ]);
    }
    return post(
        settings,
        '/v2/email/outbound-emails',
        JSON_TYPE,
        NewValue.object(members).compact(),
    );
}
