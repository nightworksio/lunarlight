// What this package answers for a vector of `vectors/http/date/`, `mail-date/`, `retry-after/`,
// `structured/dictionary/`, `host/`, `resolve/`, `base/`, `rate-limit/`, `announced/`, `link/`, `percent/`, `media/`, `cookie/`, `idempotency/`, `unanswered/`, `call/`, `authorization/`, `credential/`, `target/`, `form/`, `poll/read/`, `proxy/`, `range/`, `local/`, `session/` and `token/`, here and inside
// workerd, as the Rust crate's `tests/vectors.rs` describes them.

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Address, Range } from '@nightworksio/lunarlight-ip';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { wholeMilliseconds } from '@nightworksio/lunarlight-units';

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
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
    JAR_PER_KEY,
    JAR_TOTAL,
    Jar,
    JarError,
    Link,
    Listening,
    MediaType,
    type MediaReading,
    type Member,
    type Parameters,
    PercentError,
    type SameSite,
    SetCookie,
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
    originOf,
    withoutLogin,
    percentDecode,
    percentDecodeText,
    FORM_KEPT,
    UNRESERVED,
    percentEncode,
    percentForm,
    type Plain,
    type HttpRequest,
    jsonBodyOf,
    withHeader,
    withJson,
    type Unanswered,
    type WrittenLink,
    connected,
    refusedBeforeSending,
    unsent,
    cookieHeader,
    cookiesOf,
    announcedLengthOf,
    rateLimitWait,
    rateLimited,
    endToEnd,
    type Forwarding,
    forwardedClient,
    rangeAnswer,
    rangeReceived,
    resolve,
    retryAfter,
    customary,
    specialUse,
    type Flow,
    Session,
    SessionError,
    type Step,
    headerIn,
} from '../src/index.ts';

/**
 * The places a refusal names beside its kind: the byte of a credential's, a header's or a range's
 * fault, or the origin a next page is at where it is at one.
 */
export function places(error: unknown): Readonly<Record<string, unknown>> {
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
    if (typeof input['case'] === 'string' && input['case'].startsWith('form/')) {
        return form(input, input['case']);
    }
    if ('name' in input) {
        return host(input);
    }
    const path = typeof input['case'] === 'string' ? input['case'] : '';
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
        fields(input, ['case', 'target']);
        try {
            const target = Target.read(text(input['target']));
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
    if (path.startsWith('proxy/')) {
        return proxy(input, path);
    }
    if (path.startsWith('local/admits/')) {
        return admits(input);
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

/** What each step of a case below `cookie/jar/` came to: what was kept, or the header sent. */
function jar(input: Fields): unknown {
    fields(input, ['case', 'scope', 'per_key', 'total', 'public_suffixes', 'steps']);
    const clock = new StoppedClock(new Date(0));
    const { scope = 'origin', per_key: perKey = JAR_PER_KEY, total = JAR_TOTAL } = input;
    if (
        (scope !== 'origin' && scope !== 'host') ||
        typeof perKey !== 'number' ||
        typeof total !== 'number'
    ) {
        throw new TypeError('a jar is kept by origin or host, within counts');
    }
    const held = new Jar(clock)
        .scope(scope)
        .limits(perKey, total)
        .publicSuffixes(list(input['public_suffixes']).map(text));
    return list(input['steps']).map((written) => {
        const step = fields(written, ['at', 'url', 'set']);
        const at = step['at'];
        if (typeof at !== 'number') {
            throw new TypeError(`${JSON.stringify(at)} is no moment`);
        }
        clock.set(new Date(at * 1000));
        const url = text(step['url']);
        if (step['set'] === undefined) {
            return held.header(url)?.expose() ?? null;
        }
        return list(step['set']).map((cookie) => {
            const read = SetCookie.parse(text(cookie));
            if (read === undefined) {
                throw new TypeError(`${JSON.stringify(cookie)} is no cookie`);
            }
            try {
                held.set(url, read);
                return 'kept';
            } catch (error) {
                return (error as JarError).kind;
            }
        });
    });
}

/** What a case below `cookie/` asks: a cookie or a `Cookie` header, read or written. */
function cookie(input: Fields, path: string): unknown {
    if (path.startsWith('cookie/jar/')) {
        return jar(input);
    }
    if (path.startsWith('cookie/set/')) {
        fields(input, ['case', 'text']);
        const read = SetCookie.parse(text(input['text']));
        return read === undefined
            ? null
            : {
                  name: read.name(),
                  value: read.value().expose(),
                  expires: read.expiresAt() ?? null,
                  max_age: read.maxAgeSeconds() ?? null,
                  domain: read.domainNamed() ?? null,
                  path: read.pathNamed() ?? null,
                  secure: read.isSecure(),
                  http_only: read.isHttpOnly(),
                  same_site: read.sameSiteNamed() ?? null,
              };
    }
    if (path.startsWith('cookie/header/')) {
        fields(input, ['case', 'text']);
        return cookiesOf(text(input['text'])).map(([name, value]) => [name, value.expose()]);
    }
    if (path.startsWith('cookie/pairs/')) {
        fields(input, ['case', 'pairs']);
        const pairs = list(input['pairs']).map((pair) => {
            const [name, value] = list(pair);
            return [text(name), Secret.of(text(value))] as const;
        });
        return cookieHeader(pairs).expose();
    }
    if (!path.startsWith('cookie/write/')) {
        throw new TypeError(`${path} is no case of a cookie`);
    }
    fields(input, [
        'case',
        'name',
        'value',
        'expires',
        'max_age',
        'domain',
        'path',
        'secure',
        'http_only',
        'same_site',
    ]);
    let written = SetCookie.new(text(input['name']), Secret.of(text(input['value'])));
    const {
        expires,
        max_age: maxAge,
        domain,
        path: below,
        secure,
        http_only: httpOnly,
        same_site: sameSite,
    } = input;
    if (typeof expires === 'number') {
        written = written.expires(expires);
    }
    if (typeof maxAge === 'number') {
        written = written.maxAge(maxAge);
    }
    if (domain !== undefined) {
        written = written.domain(text(domain));
    }
    if (below !== undefined) {
        written = written.path(text(below));
    }
    if (secure === true) {
        written = written.secure();
    }
    if (httpOnly === true) {
        written = written.httpOnly();
    }
    if (sameSite !== undefined) {
        written = written.sameSite(text(sameSite) as SameSite);
    }
    return written.header().expose();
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
    fields(input, ['case', 'status', 'headers', 'body', 'reading']);
    const headers = headersOf(input);
    if (path.startsWith('call/request/')) {
        // Each header is given as the Rust runner gives it, and a refused one is thrown.
        const given = headers.reduce<HttpRequest>(
            (request, [name, value]) => withHeader(request, name, SecretText.of(value)),
            {
                method: 'POST',
                url: SecretText.of('https://api.example/'),
                headers: [],
                body: undefined,
                mostBytes: 1,
            },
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
    try {
        return { body: jsonBodyOf({ status, headers, body }, readingOf(input)) };
    } catch (refused) {
        if (refused instanceof CallError) {
            return { kind: refused.kind, status: refused.status, said: refused.said ?? null };
        }
        throw refused;
    }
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
    fields(input, ['case', 'kind', 'url', 'reason', 'attempts']);
    const attempts = input['attempts'];
    if (typeof attempts !== 'number') {
        throw new TypeError(`${JSON.stringify(attempts)} is no count`);
    }
    const error = new HttpError(kind, text(input['url']), text(input['reason']), attempts);
    return {
        kind: error.kind,
        url: error.url,
        reason: error.reason,
        attempts: error.attempts,
        connected: error.connected(),
    };
}

/** What a case below `idempotency/` asks: a key checked, made from random bytes, or read. */
function idempotency(input: Fields, path: string): unknown {
    if (path.startsWith('idempotency/random/')) {
        fields(input, ['case', 'hex']);
        const hex = text(input['hex']);
        const bytes = Uint8Array.from(hex.match(/../g) ?? [], (pair) => Number.parseInt(pair, 16));
        return IdempotencyKey.fromRandom(bytes).asStr();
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

/** What a case below `percent/` asks: a text encoded, decoded into its bytes, or decoded strictly. */
function percent(input: Fields, path: string): unknown {
    if (path.startsWith('percent/encode/')) {
        fields(input, ['case', 'text', 'kept', 'form']);
        const kept = input['kept'] === undefined ? '' : text(input['kept']);
        return percentEncode(
            text(input['text']),
            kept,
            input['form'] === true ? FORM_KEPT : UNRESERVED,
        );
    }
    fields(input, ['case', 'text']);
    if (path.startsWith('percent/form/')) {
        return percentForm(text(input['text']));
    }
    if (path.startsWith('percent/decode/')) {
        return [...percentDecode(text(input['text']))];
    }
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

/** Whether the request of a case below `local/admits/` is let through where its API listens. */
function admits(input: Fields): unknown {
    fields(input, ['case', 'listening', 'headers']);
    const place = fields(input['listening'], ['port', 'encrypted', 'beyond', 'names']);
    let listening = Listening.here(number(place['port']));
    if (place['encrypted'] === true) {
        listening = listening.encrypted();
    }
    if (place['beyond'] === true) {
        listening = listening.beyond();
    }
    for (const name of list(place['names'])) {
        listening = listening.named(HostName.of(text(name)));
    }
    listening.admits(headersOf(input));
    return true;
}

/** Asks for each of `urls` in turn with `GET`, and finds the status each was answered with. */
function eachOf(urls: readonly string[]): Flow<number[]> {
    let found: number[] = [];
    const get = (url: string) => httpRequest({ method: 'GET', url: SecretText.of(url) });
    return {
        start: () => {
            found = [];
            return get(text(urls[0]));
        },
        answer: (response): Step<number[]> => {
            found.push(response.status);
            const next = urls[found.length];
            return next === undefined
                ? { act: 'done', found }
                : { act: 'send', request: get(next) };
        },
    };
}

/**
 * What the flows of a case below `session/signed/` came to, sent one after another through one
 * session: each request sent, with its `Cookie` and the header the session rides in, and what each
 * flow found, or why it failed.
 */
function signed(input: Fields): unknown {
    fields(input, ['case', 'session', 'runs', 'answers']);
    const setup = fields(input['session'], ['opening', 'sign_in', 'header', 'refused_with']);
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
    const answers = list(input['answers']).map((held) => {
        const answered = fields(held, ['status', 'headers']);
        return { status: number(answered['status']), headers: headersOf(answered), body: '' };
    });
    const shown = (request: HttpRequest, name: string | undefined) =>
        name === undefined ? null : (headerIn(request, name)?.expose() ?? null);
    const sent: unknown[] = [];
    const runs: unknown[] = [];
    let at = 0;
    for (const urls of list(input['runs'])) {
        const flow = session.signed(eachOf(list(urls).map(text)));
        let request = flow.start();
        for (;;) {
            sent.push({
                request: `${request.method} ${request.url.expose()}`,
                cookie: shown(request, 'Cookie'),
                header: shown(request, header),
            });
            const response = answers[at];
            if (response === undefined) {
                throw new TypeError('the vector answers each request sent');
            }
            at += 1;
            let step: Step<number[]>;
            try {
                step = flow.answer(response);
            } catch (error) {
                if (!(error instanceof SessionError)) {
                    throw error;
                }
                runs.push({ error: error.kind, status: error.status });
                break;
            }
            if (step.act === 'done') {
                runs.push({ found: step.found });
                break;
            }
            request = step.request;
        }
    }
    if (at !== answers.length) {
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
    fields(input, ['case', 'cursor', 'most_pages', 'remembered', 'whole', 'pages']);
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
