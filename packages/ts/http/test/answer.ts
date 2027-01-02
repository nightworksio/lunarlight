// What this package answers for a vector of `vectors/http/date/`, `mail-date/`, `retry-after/`,
// `structured/dictionary/`, `host/`, `resolve/`, `base/`, `rate-limit/`, `refusal/`, `announced/`, `link/`, `percent/`, `media/`, `cookie/`, `idempotency/`, `unanswered/`, `call/`, `authorization/`, `credential/`, `target/`, `form/`, `multipart/`, `poll/read/`, `proxy/`, `range/`, `received/`, `local/`, `session/`, `token/`, `coding/`, `bound/`, `security/`, `quota/` and `retirement/`, here and inside
// workerd, as the Rust crate's `tests/vectors.rs` describes them.

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Address, Range } from '@nightworksio/lunarlight-ip';
import { Bound, Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { wholeMilliseconds } from '@nightworksio/lunarlight-units';

import { driven, each } from '../../tools/flows.ts';
import {
    type Fields,
    fields,
    hexBytes,
    list,
    number,
    optional,
    text,
} from '../../tools/vectors.ts';

import { bound } from './answer-bound.ts';
import { coding } from './answer-coding.ts';
import { cookie } from './answer-cookie.ts';
import { kept } from './answer-kept.ts';
import { multipart } from './answer-multipart.ts';
import { received } from './answer-received.ts';
import { written } from './answer-written.ts';
import {
    type After,
    Cursor,
    ReadBack,
    Stamped,
    Validators,
    httpRequest,
    timestamp,
    Authorization,
    type Bare,
    ByteRange,
    ByteRangeError,
    ByteRanges,
    ContentRange,
    type Part,
    Base,
    CallError,
    Form,
    FormLimits,
    Credential,
    CredentialError,
    HeaderError,
    type Headers,
    HostName,
    HostNameError,
    HttpError,
    IdempotencyKey,
    IdempotencyKeyError,
    type Item,
    Jar,
    Link,
    Listening,
    MediaType,
    type MediaReading,
    MultipartError,
    type Member,
    type Parameters,
    PercentError,
    type QueryReading,
    StructuredError,
    Target,
    TargetError,
    dictionary,
    httpDate,
    mailDate,
    graphqlEndpoint,
    hasLogin,
    hostAndPort,
    isSegmentValue,
    isToken,
    NextPageError,
    linksAsWrittenOf,
    nextPageAsWrittenOf,
    nextPageOf,
    linksLenientOf,
    linksOf,
    misdirected,
    originOf,
    withoutLogin,
    percentDecodeText,
    type Plain,
    type HttpRequest,
    jsonBodyOf,
    withHeader,
    withJson,
    type Unanswered,
    type Unconnected,
    type WrittenLink,
    connected,
    refusedBeforeSending,
    unsent,
    announcedLengthOf,
    rateLimitWait,
    rateLimited,
    refusalOf,
    endToEnd,
    type Forwarding,
    forwardedClient,
    rangeAnswer,
    rangeReceived,
    resolve,
    retryAfter,
    customary,
    specialUse,
    Session,
    SessionError,
    headerIn,
    shownHeader,
    shownHeaders,
    withholdsHeader,
    staysHere,
    writeHttpDate,
} from '../src/index.ts';

/**
 * The places a refusal names beside its kind: the byte of a credential's, a header's or a range's
 * fault, the byte of a body a form in parts is refused at and the part where it is in one, or the
 * origin a next page is at where it is at one.
 */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    if (error instanceof MultipartError) {
        return error.part === undefined ? { at: error.at } : { at: error.at, part: error.part };
    }
    if (error instanceof NextPageError) {
        return error.origin === undefined ? {} : { origin: error.origin };
    }
    return error instanceof CredentialError ||
        error instanceof HeaderError ||
        error instanceof ByteRangeError
        ? { at: error.at }
        : {};
}

/**
 * What this package answers for `input`: a host's `name`, a base's, a rate limit's or a link's case
 * with the `case` it is of, a `reference` and its `base`, a date's `text`, a response's `headers`, or a
 * `field`.
 */
export function answer(input: Fields): unknown {
    if (typeof input['case'] === 'string' && input['case'].startsWith('cookie/')) {
        return cookie(input, input['case']);
    }
    if (typeof input['case'] === 'string' && input['case'].startsWith('coding/')) {
        return coding(input, input['case']);
    }
    if (typeof input['case'] === 'string' && input['case'].startsWith('form/')) {
        return form(input, input['case']);
    }
    if (typeof input['case'] === 'string' && input['case'].startsWith('multipart/')) {
        return multipart(input, input['case']);
    }
    if (typeof input['case'] === 'string' && input['case'].startsWith('call/unsendable/')) {
        return unsendableCall(input);
    }
    if (typeof input['case'] === 'string' && input['case'].startsWith('bound/')) {
        return bound(input);
    }
    if ('security' in input || 'limits' in input || 'retirement' in input) {
        return written(input);
    }
    const path = typeof input['case'] === 'string' ? input['case'] : '';
    if ('name' in input && !path.startsWith('credential/')) {
        return host(input);
    }
    if (/^(?:cache-control|entity-tag|conditions)\//.test(path)) {
        return kept(path, input);
    }
    if (path.startsWith('date-write/')) {
        fields(input, ['case', 'seconds']);
        return writeHttpDate(number(input['seconds'])) ?? null;
    }
    if (path.startsWith('mail-date/')) {
        fields(input, ['case', 'text']);
        return mailDate(text(input['text'])) ?? null;
    }
    if (path.startsWith('base/')) {
        return base(input, path);
    }
    if (path.startsWith('rate-limit/')) {
        fields(input, ['case', 'status', 'headers']);
        const status = input['status'];
        if (typeof status !== 'number') {
            throw new TypeError(`${JSON.stringify(status)} is no status`);
        }
        const response = { status, headers: headersOf(input), body: '' };
        return { limited: rateLimited(response), wait: millis(rateLimitWait(response)) };
    }
    if (path.startsWith('refusal/')) {
        fields(input, ['case', 'status', 'headers']);
        const status = input['status'];
        if (typeof status !== 'number') {
            throw new TypeError(`${JSON.stringify(status)} is no status`);
        }
        return refusalOf({ status, headers: headersOf(input), body: '' }) ?? null;
    }
    if (path.startsWith('announced/')) {
        fields(input, ['case', 'status', 'headers']);
        const status = input['status'];
        if (typeof status !== 'number') {
            throw new TypeError(`${JSON.stringify(status)} is no status`);
        }
        const length = announcedLengthOf({ status, headers: headersOf(input), body: '' });
        return length === undefined ? null : Number(length);
    }
    if (path.startsWith('media/')) {
        fields(input, ['case', 'text', 'reading']);
        const media = MediaType.read(text(input['text']), readingOf(input));
        return media === undefined
            ? null
            : {
                  essence: media.essence(),
                  type: media.type(),
                  subtype: media.subtype(),
                  suffix: media.suffix() ?? null,
                  json: media.isJson(),
                  xml: media.isXml(),
                  parameters: media.parameters(),
                  written: media.written(),
              };
    }
    if (path.startsWith('target/')) {
        fields(input, ['case', 'target', 'query_reading']);
        try {
            const target = Target.read(
                text(input['target']),
                Target.MOST_BYTES,
                text(input['query_reading'] ?? 'strict') as QueryReading,
            );
            return {
                path: target.path(),
                query: target.query() ?? null,
                segments: target.segments(),
                pairs: target.pairs().map(([name, value]) => [name, value ?? null]),
            };
        } catch (refused) {
            if (refused instanceof TargetError) {
                return { kind: refused.kind, at: refused.at };
            }
            throw refused;
        }
    }
    if (path.startsWith('authorization/write/')) {
        const given = fields(input, ['case', 'user', 'password', 'named']);
        const password =
            given['named'] === undefined
                ? Secret.of(text(given['password']))
                : Secret.named(text(given['named']), text(given['password']));
        const written = Authorization.basicHeader(text(given['user']), password);
        return written === undefined
            ? null
            : { value: written.expose(), shown: written.redacted() };
    }
    if (path.startsWith('credential/header/')) {
        const given = fields(input, ['case', 'name', 'value', 'credential', 'named']);
        const value = SecretText.of(text(given['value']));
        const credential = optional(given['credential']);
        const named = optional(given['named']);
        return shownHeader(
            text(given['name']),
            credential === undefined ? value : value.andSecret(new Secret(credential, named)),
        );
    }
    if (path.startsWith('credential/drawn/')) {
        const given = fields(input, ['case', 'name', 'texts']);
        const name = text(given['name']);
        return list(given['texts']).map((one) => shownHeader(name, SecretText.of(text(one))));
    }
    if (path.startsWith('credential/names/')) {
        return list(fields(input, ['case', 'texts'])['texts']).map((one) =>
            withholdsHeader(text(one)),
        );
    }
    if (path.startsWith('credential/lines/')) {
        const given = fields(input, ['case', 'name', 'lines']);
        const name = text(given['name']);
        const lines = list(given['lines']).map(
            (line) => [name, SecretText.of(text(line))] as const,
        );
        return shownHeaders(lines).map(([, line]) => line);
    }
    if (path.startsWith('credential/')) {
        const given = fields(input, ['case', 'credential', 'scheme', 'named']);
        const credential = Credential.of(
            given['named'] === undefined
                ? Secret.of(text(given['credential']))
                : Secret.named(text(given['named']), text(given['credential'])),
        );
        const value =
            given['scheme'] === undefined
                ? credential.value()
                : credential.under(text(given['scheme']));
        return { value: value.expose(), shown: value.redacted() };
    }
    if (path.startsWith('authorization/')) {
        fields(input, ['case', 'headers']);
        const read = Authorization.read(headersOf(input));
        const basic = read?.basic();
        return read === undefined
            ? null
            : {
                  scheme: read.scheme(),
                  token68: read.token68()?.expose() ?? null,
                  parameters: read.parameters().map(([name, value]) => [name, value.expose()]),
                  bearer: read.bearer()?.expose() ?? null,
                  basic: basic === undefined ? null : basic.map((part) => part.expose()),
              };
    }
    if (path.startsWith('call/')) {
        return call(input, path);
    }
    if (path.startsWith('unanswered/')) {
        return unanswered(input, path);
    }
    if (path.startsWith('idempotency/')) {
        return idempotency(input, path);
    }
    if (path.startsWith('percent/')) {
        return percent(input, path);
    }
    if (path.startsWith('poll/read/')) {
        return poll(input);
    }
    if (path.startsWith('range/')) {
        return range(input, path);
    }
    if (path.startsWith('received/')) {
        return received(input);
    }
    if (path.startsWith('proxy/')) {
        return proxy(input, path);
    }
    if (path.startsWith('local/url/')) {
        return staysHere(text(fields(input, ['case', 'url'])['url']));
    }
    if (path.startsWith('local/')) {
        return admits(input, path);
    }
    if (path.startsWith('session/signed/')) {
        return signed(input);
    }
    if (path.startsWith('token/check/')) {
        fields(input, ['case', 'text']);
        return isToken(text(input['text']));
    }
    if (path.startsWith('segment/check/')) {
        fields(input, ['case', 'text']);
        return isSegmentValue(text(input['text']));
    }
    if (path.startsWith('next/')) {
        fields(input, ['case', 'headers', 'page', 'reading']);
        const response = { status: 200, headers: headersOf(input), body: '' };
        if (input['reading'] === 'as_written') {
            const next = nextPageAsWrittenOf(response, text(input['page']));
            if (next?.next === 'untaken') {
                const { link, why } = next;
                const origin = why.kind === 'elsewhere' ? (why.origin ?? null) : null;
                return { untaken: why.kind, target: link.targetUnchecked().expose(), origin };
            }
            return next?.url.expose() ?? null;
        }
        return nextPageOf(response, text(input['page']))?.expose() ?? null;
    }
    if (path.startsWith('link/')) {
        fields(input, ['case', 'headers', 'reading']);
        const response = { status: 200, headers: headersOf(input), body: '' };
        if (input['reading'] === 'as_written') {
            return linksAsWrittenOf(response).map(shown);
        }
        const read = readingOf(input) === 'lenient' ? linksLenientOf : linksOf;
        return read(response).map(shown);
    }
    if ('reference' in input) {
        fields(input, ['base', 'reference']);
        return resolve(text(input['base']), text(input['reference'])) ?? null;
    }
    if ('text' in input) {
        fields(input, ['text']);
        return httpDate(text(input['text'])) ?? null;
    }
    if ('headers' in input) {
        fields(input, ['headers']);
        return millis(retryAfter(headersOf(input)));
    }
    fields(input, ['field']);
    try {
        const members = dictionary(text(input['field']));
        return { members: [...members].map(([key, member]) => [key, memberOf(member)]) };
    } catch (refused) {
        if (refused instanceof StructuredError) {
            return { malformed: refused.at };
        }
        throw refused;
    }
}

/**
 * What a host name below `host/` reads as, the fault it is refused for, whether it is another, or
 * which special-use name it is under.
 */
function host(input: Fields): unknown {
    const path = text(input['case']);
    if (path.startsWith('host/special/')) {
        fields(input, ['case', 'name']);
        const name = text(input['name']);
        return { special_use: specialUse(name) ?? null, customary: customary(name) ?? null };
    }
    if (path.startsWith('host/same/')) {
        fields(input, ['case', 'name', 'other']);
        return HostName.of(text(input['name'])).same(HostName.of(text(input['other'])));
    }
    fields(input, ['case', 'name']);
    try {
        const name = HostName.of(text(input['name']));
        if (!path.startsWith('host/read/')) {
            throw new TypeError(`${path} names a host name, which is no refusal`);
        }
        return { folded: name.folded(), rooted: name.rooted(), labels: name.labels() };
    } catch (refused) {
        if (refused instanceof HostNameError && path.startsWith('host/refused/')) {
            return { kind: refused.kind, at: refused.at };
        }
        throw refused;
    }
}

/**
 * What a case below `form/` asks: each field of a form read within its limits and the first name
 * given twice, or the one value of a name.
 */
function form(input: Fields, path: string): unknown {
    fields(input, ['case', 'text', 'name', 'most_bytes', 'most_fields']);
    let limits = new FormLimits();
    if (input['most_bytes'] !== undefined) {
        limits = limits.bytes(number(input['most_bytes']));
    }
    if (input['most_fields'] !== undefined) {
        limits = limits.fields(number(input['most_fields']));
    }
    // A refusal is a `FormError`, whose kind the runner answers with.
    const read = Form.read(text(input['text']), limits);
    if (path.startsWith('form/get/')) {
        return read.get(text(input['name']))?.expose() ?? null;
    }
    if (!path.startsWith('form/read/')) {
        throw new TypeError(`${path} is no case of a form`);
    }
    return {
        fields: read.fields().map(([name, value]) => [name, value.expose()]),
        repeated: read.repeated() ?? null,
    };
}

/**
 * What a case below `base/` asks: how a text reads, whether a URL is below a base, an origin, an
 * authority's host and port, whether a URL carries a login and what it is without it, or the
 * GraphQL endpoint beside a REST API.
 */
function base(input: Fields, path: string): unknown {
    if (path.startsWith('base/authority/')) {
        fields(input, ['case', 'authority']);
        // A refusal is an `AuthorityError`, whose kind the runner answers with.
        const [host, port] = hostAndPort(text(input['authority']));
        return { host, port: port ?? null };
    }
    if (path.startsWith('base/origin/')) {
        fields(input, ['case', 'url']);
        return originOf(text(input['url'])) ?? null;
    }
    if (path.startsWith('base/login/')) {
        fields(input, ['case', 'url']);
        const url = text(input['url']);
        return { login: hasLogin(url), without: withoutLogin(url) ?? null };
    }
    if (path.startsWith('base/graphql/')) {
        fields(input, ['case', 'base', 'version']);
        return graphqlEndpoint(text(input['base']), text(input['version']));
    }
    if (path.startsWith('base/below/')) {
        fields(input, ['case', 'base', 'url']);
        return Base.new(text(input['base']), 'allowed').holds(text(input['url']));
    }
    if (!path.startsWith('base/read/')) {
        throw new TypeError(`${path} is no case of a base`);
    }
    fields(input, ['case', 'text', 'plain', 'endpoint']);
    const written = text(input['plain']);
    if (!['refused', 'loopback', 'allowed'].includes(written)) {
        throw new TypeError(`no such plain: ${written}`);
    }
    const plain = written as Plain;
    // A refusal is a `BaseError`, whose kind the runner answers with.
    const read =
        input['endpoint'] === true
            ? Base.endpoint(text(input['text']), plain)
            : Base.new(text(input['text']), plain);
    return { origin: read.origin(), path: read.path(), query: read.query() ?? null };
}

/** How the case says a media type is read: strictly where it says nothing. */
function readingOf(input: Fields): MediaReading {
    const reading = input['reading'] === undefined ? 'strict' : text(input['reading']);
    if (reading !== 'strict' && reading !== 'lenient') {
        throw new TypeError(`${reading} is no reading`);
    }
    return reading;
}

/** What a case below `call/` asks: an answer's body read, or a request made to send JSON. */
function call(input: Fields, path: string): unknown {
    fields(input, ['case', 'status', 'headers', 'body', 'reading', 'most_bytes']);
    const headers = headersOf(input);
    if (path.startsWith('call/request/')) {
        // Each header is given as the Rust runner gives it, and a refused one is thrown.
        const given = headers.reduce<HttpRequest>(
            (request, [name, value]) => withHeader(request, name, SecretText.of(value)),
            httpRequest({
                method: 'POST',
                url: SecretText.of('https://api.example/'),
                mostBytes: 1,
            }),
        );
        const request = withJson(given, text(input['body']));
        return {
            headers: request.headers.map(([name, value]) => [name, value.expose()]),
            body: request.body,
        };
    }
    if (!path.startsWith('call/answer/')) {
        throw new TypeError(`${path} is no case of a call`);
    }
    const { status, body } = input;
    if (typeof status !== 'number' || (body !== null && typeof body !== 'string')) {
        throw new TypeError('an answer has a status and a body or none');
    }
    const read =
        input['most_bytes'] === undefined ? {} : { mostBytes: number(input['most_bytes']) };
    try {
        return { body: jsonBodyOf({ status, headers, body, ...read }, readingOf(input)) };
    } catch (refused) {
        if (refused instanceof CallError) {
            return {
                kind: refused.kind,
                status: refused.status,
                said: refused.answered ?? null,
                most_bytes: refused.mostBytes ?? null,
            };
        }
        throw refused;
    }
}

/**
 * What a case below `call/unsendable/` asks: the refusal of the first header given that cannot be
 * written, naming the secret the fault is in, and the reason of the `unsendable` error a client
 * gives up with, or `null` where the request is sent.
 */
function unsendableCall(input: Fields): unknown {
    fields(input, ['case', 'url', 'headers', 'name', 'text', 'value', 'named']);
    const url = SecretText.of(text(input['url']));
    const secret = new Secret(text(input['value']), optional(input['named']));
    const given: [string, SecretText][] = [
        ...headersOf(input).map(
            ([name, value]) => [name, SecretText.of(value)] as [string, SecretText],
        ),
        [text(input['name']), SecretText.of(text(input['text'])).andSecret(secret)],
    ];
    let request = httpRequest({ method: 'GET', url, mostBytes: 1 });
    try {
        for (const [name, value] of given) {
            request = withHeader(request, name, value);
        }
    } catch (fault) {
        if (!(fault instanceof HeaderError)) {
            throw fault;
        }
        const error = new HttpError('unsendable', url, fault.message);
        return {
            kind: fault.kind,
            at: fault.at,
            secret: fault.secretName ?? null,
            says: fault.message,
            reason: error.reason,
        };
    }
    return null;
}

/** What a case below `unanswered/` asks: what a way to go unanswered says, or the error it makes. */
function unanswered(input: Fields, path: string): unknown {
    const kind = text(input['kind']) as Unanswered;
    if (path.startsWith('unanswered/kind/')) {
        fields(input, ['case', 'kind']);
        return {
            unsent: unsent(kind),
            refused_before_sending: refusedBeforeSending(kind),
            connected: connected(kind),
        };
    }
    if (!path.startsWith('unanswered/error/')) {
        throw new TypeError(`${path} is no case of going unanswered`);
    }
    fields(input, ['case', 'kind', 'url', 'reason', 'attempts', 'unconnected']);
    const attempts = input['attempts'];
    if (typeof attempts !== 'number') {
        throw new TypeError(`${JSON.stringify(attempts)} is no count`);
    }
    const [url, reason] = [text(input['url']), text(input['reason'])];
    const why = input['unconnected'];
    const error =
        why === undefined
            ? new HttpError(kind, url, reason, attempts)
            : HttpError.unconnecting(url, text(why) as Unconnected, reason).after(attempts);
    return {
        kind: error.kind,
        url: error.url,
        reason: error.reason,
        attempts: error.attempts,
        connected: error.connected(),
        unconnected: error.unconnected ?? null,
    };
}

/** What a case below `idempotency/` asks: a key checked, made from random bytes, or read. */
function idempotency(input: Fields, path: string): unknown {
    if (path.startsWith('idempotency/random/')) {
        fields(input, ['case', 'hex']);
        return IdempotencyKey.fromRandom(hexBytes(input['hex'])).asStr();
    }
    if (path.startsWith('idempotency/read/')) {
        fields(input, ['case', 'headers']);
        return IdempotencyKey.read(headersOf(input))?.asStr() ?? null;
    }
    if (!path.startsWith('idempotency/new/')) {
        throw new TypeError(`${path} is no case of an idempotency key`);
    }
    fields(input, ['case', 'key']);
    try {
        return IdempotencyKey.new(text(input['key'])).asStr();
    } catch (refused) {
        if (refused instanceof IdempotencyKeyError) {
            return { kind: refused.kind, at: refused.at };
        }
        throw refused;
    }
}

/** What a case below `percent/text/` asks: a text decoded strictly, or where it is refused. */
function percent(input: Fields, path: string): unknown {
    fields(input, ['case', 'text']);
    if (!path.startsWith('percent/text/')) {
        throw new TypeError(`${path} is no case of percent-encoding`);
    }
    try {
        return percentDecodeText(text(input['text']));
    } catch (refused) {
        if (refused instanceof PercentError) {
            return { kind: refused.kind, at: refused.at };
        }
        throw refused;
    }
}

/** A link as a vector writes it: its target, its relations and its parameters, all exposed. */
function shown(link: Link | WrittenLink): unknown {
    return {
        target: (link instanceof Link ? link.target() : link.targetUnchecked()).expose(),
        relations: link.relations(),
        parameters: link.parameters().map(([name, value]) => [name, value.expose()]),
    };
}

/** `value` as a text, or nothing where it is `null`. */
function nullable(value: unknown): string | undefined {
    return value === null ? undefined : text(value);
}

/**
 * Whether the request of a case below `local/` is let through where its API listens: by its `Host`
 * and its `Origin`, or by the one of them its directory names.
 */
function admits(input: Fields, path: string): unknown {
    fields(input, ['case', 'listening', 'headers']);
    const place = fields(input['listening'], ['port', 'encrypted', 'beyond', 'strictly', 'names']);
    let listening = Listening.here(number(place['port']));
    if (place['encrypted'] === true) {
        listening = listening.encrypted();
    }
    if (place['beyond'] === true) {
        listening = listening.beyond();
    }
    if (place['strictly'] === true) {
        listening = listening.strictly();
    }
    for (const name of list(place['names'])) {
        listening = listening.named(HostName.of(text(name)));
    }
    const headers = headersOf(input);
    if (path.startsWith('local/host/')) {
        listening.admitsHost(headers);
    } else if (path.startsWith('local/origin/')) {
        listening.admitsOrigin(headers);
    } else {
        listening.admits(headers);
    }
    return true;
}

/**
 * What the flows of a case below `session/signed/` came to, sent one after another through one
 * session: each request sent, with its `Cookie` and the header the session rides in, and what each
 * flow found, or why it failed.
 */
function signed(input: Fields): unknown {
    fields(input, ['case', 'session', 'runs', 'answers']);
    const setup = fields(input['session'], [
        'opening',
        'sign_in',
        'header',
        'refused_with',
        'hosts',
    ]);
    const jar = new Jar(new StoppedClock(new Date(0)));
    const header = nullable(setup['header']);
    let session: Session;
    if (setup['opening'] === 'sign_in') {
        const url = SecretText.of(text(setup['sign_in']));
        session = Session.signingIn(jar, httpRequest({ method: 'POST', url }));
        if (header !== undefined) {
            session = session.carriedIn(header);
        }
    } else if (setup['opening'] === 'handed') {
        session = Session.handed(jar, text(setup['header']));
    } else {
        throw new TypeError(`${String(setup['opening'])} is no way a session is opened`);
    }
    if (setup['refused_with'] !== null) {
        session = session.refusedWith(number(setup['refused_with']));
    }
    if (setup['hosts'] !== undefined) {
        session = session.forHosts(Bound.of(list(setup['hosts']).map(text)));
    }
    const answers = list(input['answers']).map((held) => {
        const answered = fields(held, ['status', 'headers']);
        return { status: number(answered['status']), headers: headersOf(answered), body: '' };
    });
    const shown = (request: HttpRequest, name: string | undefined) =>
        name === undefined ? null : (headerIn(request, name)?.expose() ?? null);
    const sent: unknown[] = [];
    const runs: unknown[] = [];
    const answered = answers[Symbol.iterator]();
    for (const urls of list(input['runs'])) {
        const ran = driven(session.signed(each(...list(urls).map(text))), answered);
        sent.push(
            ...ran.sent.map((request) => ({
                request: `${request.method} ${request.url.expose()}`,
                cookie: shown(request, 'Cookie'),
                header: shown(request, header),
                misdirected: misdirected(request)?.kind ?? null,
            })),
        );
        if (ran.came === undefined) {
            throw new TypeError('the vector answers each request sent');
        }
        if ('found' in ran.came) {
            runs.push({ found: ran.came.found });
        } else if (ran.came.failed instanceof SessionError) {
            runs.push({ error: ran.came.failed.kind, status: ran.came.failed.status });
        } else {
            throw ran.came.failed;
        }
    }
    if (answered.next().done !== true) {
        throw new TypeError('the vector answers more than was sent');
    }
    return { sent, runs };
}

/**
 * What a case below `proxy/` answers: the client a request came from, as the proxies the caller
 * trusts name it, or the headers a proxy passes on.
 */
function proxy(input: Fields, path: string): unknown {
    if (path.startsWith('proxy/end-to-end/')) {
        fields(input, ['case', 'headers']);
        return endToEnd(headersOf(input));
    }
    fields(input, ['case', 'peer', 'headers', 'field', 'trusted']);
    const field = text(input['field']);
    if (field !== 'Forwarded' && field !== 'X-Forwarded-For') {
        throw new TypeError(`${field} is no field a proxy names a client in`);
    }
    const forwarding: Forwarding = field;
    const client = forwardedClient(
        Address.read(text(input['peer'])),
        headersOf(input),
        forwarding,
        list(input['trusted']).map((range) => Range.read(text(range))),
    );
    return {
        address: client.address.toString(),
        proto: client.proto ?? null,
        host: client.host ?? null,
    };
}

/**
 * What a case below `range/` answers: a `Range` or a `Content-Range` read, how a whole answers a
 * request's, or what came back held to what was asked. A position is its decimal digits.
 */
function range(input: Fields, path: string): unknown {
    if (path.startsWith('range/read/')) {
        fields(input, ['case', 'field']);
        const ranges = ByteRanges.read(text(input['field']));
        return { ranges: ranges.ranges().map(byteRange), written: ranges.toString() };
    }
    if (path.startsWith('range/content/')) {
        fields(input, ['case', 'field']);
        return contentRange(ContentRange.read(text(input['field'])));
    }
    if (path.startsWith('range/answer/')) {
        fields(input, ['case', 'method', 'headers', 'length']);
        const { status, contentRange: named } = rangeAnswer(
            text(input['method']),
            headersOf(input),
            BigInt(text(input['length'])),
        );
        const part = status === 206 ? named?.part() : undefined;
        return {
            status,
            content_range: named?.toString() ?? null,
            part: part === undefined ? null : { ...partOf(part), length: decimal(part.length()) },
        };
    }
    fields(input, ['case', 'asked', 'status', 'headers']);
    const asked = optional(input['asked']);
    const response = { status: number(input['status']), headers: headersOf(input), body: '' };
    const received = rangeReceived(
        asked === undefined ? undefined : ByteRanges.read(`bytes=${asked}`).ranges()[0],
        response,
    );
    return received === 'whole' ? received : contentRange(received);
}

/** A range of a `Range` as a vector holds it. */
function byteRange(range: ByteRange): unknown {
    return {
        first: decimal(range.first()),
        last: decimal(range.last()),
        suffix: decimal(range.suffixLength()),
    };
}

/** A part's first and last byte as a vector holds them. */
function partOf(part: Part | undefined): { first: string | null; last: string | null } {
    return { first: decimal(part?.first()), last: decimal(part?.last()) };
}

/** A `Content-Range` as a vector holds it. */
function contentRange(range: ContentRange): unknown {
    return {
        ...partOf(range.part()),
        complete: decimal(range.complete()),
        written: range.toString(),
    };
}

/** A time in nanoseconds as a vector holds it: its decimal digits, or `null`. */
function decimal(at: bigint | undefined): string | null {
    return at === undefined ? null : at.toString();
}

/**
 * What a read of a listing below `poll/read/` came to: the headers its first page is asked with, how
 * many pages it weighed, whether the listing changed and the read was cut, the newest time read,
 * the ids of the items fresh to the poll, and the cursor it leaves.
 */
function poll(input: Fields): unknown {
    fields(input, ['case', 'cursor', 'most_pages', 'remembered', 'whole', 'conditional', 'pages']);
    const kept = fields(input['cursor'], ['etag', 'last_modified', 'mark', 'seen']);
    const mark = nullable(kept['mark']);
    const cursor = new Cursor(
        new Validators(nullable(kept['etag']), nullable(kept['last_modified'])),
        mark === undefined ? undefined : timestamp(mark),
        list(kept['seen']).map(text),
    );
    const most = number(input['most_pages']);
    const read =
        input['whole'] === true ? ReadBack.whole(cursor, most) : new ReadBack(cursor, most);
    if (input['conditional'] === true) {
        read.conditional();
    }
    const found: string[] = [];
    const asked = read.asked(
        httpRequest({ method: 'GET', url: SecretText.of('https://api.example/items') }),
    );
    const pages = list(input['pages']).map((page) =>
        fields(page, ['status', 'headers', 'items', 'after']),
    );
    let at: number | undefined = 0;
    while (at !== undefined) {
        const page = pages[at];
        if (page === undefined) {
            throw new TypeError(`the vector names no page ${at}`);
        }
        const items = list(page['items']).map((item) => {
            const [id, time] = list(item);
            const written = nullable(time);
            return written === undefined
                ? new Stamped(text(id), undefined)
                : Stamped.written(text(id), written);
        });
        const response = { status: number(page['status']), headers: headersOf(page), body: '' };
        const onward = read.page(response, items);
        // A success, `2xx`, lists items; no other answer does.
        if (response.status >= 200 && response.status < 300) {
            found.push(...items.filter((item) => read.fresh(item)).map((item) => item.id));
        }
        if (!onward) {
            break;
        }
        const named = text(page['after']);
        const after: After<number> =
            named === 'page' ? { page: at + 1 } : named === 'unfollowed' ? 'unfollowed' : 'end';
        at = read.onward(after);
    }
    const next = read.cursor(number(input['remembered']));
    return {
        asked: asked.headers.map(([name, value]) => [name, value.expose()]),
        pages: read.pages,
        changed: read.changed,
        cut: read.cut,
        newest: decimal(read.newest),
        found,
        cursor: {
            etag: next.validators.etag ?? null,
            last_modified: next.validators.lastModified ?? null,
            mark: decimal(next.mark),
            seen: next.seen,
        },
    };
}

/** The headers of a vector, each name and value. */
function headersOf(input: Fields): Headers {
    return list(input['headers']).map((pair) => {
        const [name, value] = list(pair);
        return [text(name), text(value)] as const;
    });
}

/** A wait in nanoseconds as a vector holds it: its whole milliseconds, as Rust's `as_millis` counts them. */
function millis(wait: bigint | undefined): number | null {
    return wait === undefined ? null : wholeMilliseconds(wait);
}

function memberOf(member: Member): unknown {
    return 'items' in member
        ? { inner: member.items.map(itemOf), parameters: parametersOf(member.parameters) }
        : itemOf(member);
}

function itemOf(item: Item): unknown {
    return { item: bareOf(item.bare), parameters: parametersOf(item.parameters) };
}

function parametersOf(parameters: Parameters): unknown {
    return [...parameters].map(([key, bare]) => [key, bareOf(bare)]);
}

function bareOf(bare: Bare): unknown {
    switch (bare.kind) {
        case 'decimal':
            return { decimal: bare.thousandths };
        case 'bytes':
            return { bytes: [...bare.value] };
        default:
            return { [bare.kind]: bare.value };
    }
}
