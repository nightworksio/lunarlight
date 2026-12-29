// What this package answers for a vector of `vectors/oauth/`, here and inside workerd, as the Rust
// crate's `tests/vectors.rs` describes them. The first directories of a case say what it does, so
// each input is handed over with its case's path as `case`.

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Limits, fromJws } from '@nightworksio/lunarlight-crypto';
import { verify } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { type HttpRequest, exposedBody, misdirected } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { wholeSeconds } from '@nightworksio/lunarlight-units';

import {
    type Fields,
    fields,
    list,
    mostBytesPlaces,
    optional,
    placesNamed,
    text,
} from '../../tools/vectors.ts';
import type { Vector } from '../../tools/vectors.ts';
import {
    type AccessToken,
    AccessTokens,
    Assertion,
    Authorization,
    type BearerFault,
    Client,
    Device,
    DeviceAuthorization,
    ENDPOINTS,
    type Encoding,
    Exchange,
    Failure,
    Grant,
    Held,
    INTERVAL,
    Introspector,
    JwkSigner,
    LISTS,
    Metadata,
    Polling,
    type Preview,
    ProtectedResource,
    ProviderKeys,
    Refused,
    Revocation,
    State,
    type Tell,
    Token,
    TokenForm,
    Verifier,
    WellKnown,
    bearerChallenge,
    bearerStatus,
    callback,
} from '../src/index.ts';
import { auth0, forge, google, keycloak, microsoft, okta } from '../src/vendors.ts';

/**
 * The places a refusal names beside its kind: the most bytes read of an answer too long, the
 * endpoint of a service's metadata it is about, and what is wrong with a URL refused.
 */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    return { ...mostBytesPlaces(error), ...placesNamed('endpoint', 'fault')(error) };
}

/** `vectors`, each with its path in its input, as {@link answer} reads it. */
export function withCases(vectors: readonly Vector[]): Vector[] {
    return vectors.map((vector) => ({ ...vector, input: { ...vector.input, case: vector.path } }));
}

/** The kinds of case, by the directories a case is in. */
const KINDS: readonly (readonly [string, (input: Fields) => unknown])[] = [
    ['request/', request],
    ['preview/', preview],
    ['token/', token],
    ['refusal/', refusal],
    ['held/', held],
    ['keys/', keys],
    ['assertion/', assertion],
    ['pkce/', pkce],
    ['authorization/', authorization],
    ['callback/', returned],
    ['device/request/', deviceRequest],
    ['device/preview/', devicePreview],
    ['device/read/', deviceRead],
    ['device/poll/', poll],
    ['revocation/request/', revocationRequest],
    ['revocation/preview/', revocationPreview],
    ['revocation/read/', revocationRead],
    ['discovery/url/', discoveryUrl],
    ['discovery/read/', discoveryRead],
    ['access/', (input) => access(input, formOf(input['form']))],
    ['introspection/request/', introspectionRequest],
    ['introspection/check/', introspectionCheck],
    ['resource/write/', resourceWrite],
    ['resource/read/', resourceRead],
    ['challenge/', challenge],
    ['vendors/microsoft/endpoints/', endpoints],
    ['vendors/microsoft/tenant/', tenant],
    ['vendors/microsoft/scope/', scope],
    ['vendors/google/table/', table],
    ['vendors/google/audience/', audience],
    ['vendors/forge/endpoints/', forgeEndpoints],
    ['vendors/forge/info/request/', tokenInfoRequest],
    ['vendors/forge/info/read/', tokenInfoRead],
    ['vendors/access/', (input) => access(input, vendorForm(input))],
];

/** What this package answers for `input`, the case it is of named by `case`. */
export function answer(input: Fields): unknown {
    const { case: path, ...rest } = input;
    const kind = KINDS.find(([directory]) => text(path).startsWith(directory));
    if (kind === undefined) {
        throw new TypeError(`no kind of case ${text(path)}`);
    }
    return kind[1](rest);
}

function secret(value: unknown): Secret {
    return Secret.of(text(value));
}

function allowingHttp(input: Fields): boolean {
    return input['allowing_http'] === true;
}

function client(value: unknown): Client {
    const given = fields(value, ['proof', 'id', 'secret', 'assertion', 'only_to']);
    switch (text(given['proof'])) {
        case 'public':
            return Client.public(text(given['id']));
        case 'unnamed':
            return Client.unnamed();
        case 'basic':
            return Client.basic(text(given['id']), boundSecret(given));
        case 'post':
            return Client.post(text(given['id']), boundSecret(given));
        default:
            return Client.assertion(optional(given['id']), secret(given['assertion']));
    }
}

/** The client's secret, bound to the hosts `only_to` names where the client has it. */
function boundSecret(client: Fields): Secret {
    const made = secret(client['secret']);
    const hosts = client['only_to'];
    return hosts === undefined ? made : made.onlyTo(list(hosts).map(text));
}

function grant(value: unknown): Grant {
    const given = fields(value, [
        'type',
        'refresh_token',
        'assertion',
        'code',
        'redirect_uri',
        'code_verifier',
        'subject_token',
        'subject_token_type',
        'actor_token',
        'actor_token_type',
        'device_code',
        'grant_type',
    ]);
    switch (text(given['type'])) {
        case 'client_credentials':
            return Grant.clientCredentials();
        case 'refresh_token':
            return Grant.refresh(secret(given['refresh_token']));
        case 'jwt_bearer':
            return Grant.jwtBearer(secret(given['assertion']));
        case 'authorization_code': {
            const verifier = optional(given['code_verifier']);
            return Grant.authorizationCode(
                secret(given['code']),
                optional(given['redirect_uri']),
                verifier === undefined ? undefined : Verifier.of(Secret.of(verifier)),
            );
        }
        case 'token_exchange': {
            const exchange = new Exchange(
                secret(given['subject_token']),
                text(given['subject_token_type']),
            );
            return Grant.tokenExchange(
                given['actor_token'] === undefined
                    ? exchange
                    : exchange.actor(secret(given['actor_token']), text(given['actor_token_type'])),
            );
        }
        case 'device_code':
            return Grant.deviceCode(secret(given['device_code']));
        default:
            return Grant.extension(text(given['grant_type']));
    }
}

/** The grant `input` gives, with its parameters and its settings. */
function given(input: Fields): Grant {
    fields(input, [
        'endpoint',
        'client',
        'grant',
        'params',
        'allowing_http',
        'order',
        'encoding',
        'within',
        'agent',
        'again',
    ]);
    let made = grant(input['grant']);
    for (const param of list(input['params'])) {
        const [what, value, more] = list(param).map(text);
        const given = text(value);
        const with_ = {
            scope: () => made.scope(given),
            resource: () => made.resource(given),
            audience: () => made.audience(given),
            requested_token_type: () => made.requestedTokenType(given),
            with: () => made.with(given, text(more)),
        }[text(what) as 'scope'];
        made = with_();
    }
    return set(made, input);
}

function request(input: Fields): unknown {
    return sent(given(input).request(text(input['endpoint']), client(input['client'])), input);
}

/** What `request` is, as a vector writes it. */
function sent(request: HttpRequest, input: Fields): unknown {
    return {
        method: request.method,
        url: request.url.expose(),
        headers: request.headers.map(([name, value]) => [name, value.expose()]),
        body: exposedBody(request) ?? '',
        ...(input['within'] === undefined ? {} : { most: request.mostBytes }),
        ...(binds(input) ? { misdirected: misdirection(request) } : {}),
    };
}

/** Whether `input` binds its client's secret to hosts. */
function binds(input: Fields): boolean {
    const client = input['client'];
    return client !== undefined && fields(client)['only_to'] !== undefined;
}

/** Why `request` may not be sent where it goes, by its kind and the host, or `null` where it may. */
function misdirection(request: HttpRequest): unknown {
    const refused = misdirected(request);
    return refused === undefined ? null : { kind: refused.kind, host: refused.host ?? null };
}

function preview(input: Fields): unknown {
    return given(input).preview(text(input['endpoint']), client(input['client']));
}

/** What is set on a request the way a grant's are. */
interface Settings<Made> {
    allowingHttp(): Made;
    order(names: readonly string[]): Made;
    encoding(encoding: Encoding): Made;
    within(bytes: number): Made;
    identified(agent: string): Made;
}

/** `made` with the order, the encoding, the bound and the agent `input` gives, each where it gives one. */
function settings<Made extends Settings<Made>>(made: Made, input: Fields): Made {
    let set = made;
    if (input['order'] !== undefined) {
        set = set.order(list(input['order']).map(text));
    }
    if (input['encoding'] !== undefined) {
        set = set.encoding(text(input['encoding']) as Encoding);
    }
    if (input['within'] !== undefined) {
        set = set.within(Number(input['within']));
    }
    if (input['agent'] !== undefined) {
        set = set.identified(text(input['agent']));
    }
    return set;
}

/** `made` with `allowing_http` where `input` asks, and every setting of `input`, and of its `again` after them. */
function set<Made extends Settings<Made>>(made: Made, input: Fields): Made {
    const allowed = allowingHttp(input) ? made.allowingHttp() : made;
    const once = settings(allowed, input);
    return input['again'] === undefined
        ? once
        : settings(once, fields(input['again'], ['order', 'encoding', 'within', 'agent']));
}

const POSTED = [
    'endpoint',
    'client',
    'params',
    'allowing_http',
    'order',
    'encoding',
    'within',
    'agent',
    'again',
] as const;

/** The device authorization `input` gives. */
function deviceAuthorization(input: Fields): DeviceAuthorization {
    fields(input, POSTED);
    let made = DeviceAuthorization.of();
    for (const param of list(input['params'])) {
        const [what, name, value] = list(param).map(text);
        made = text(what) === 'scope' ? made.scope(text(name)) : made.with(text(name), text(value));
    }
    return set(made, input);
}

function deviceRequest(input: Fields): unknown {
    return sent(
        deviceAuthorization(input).request(text(input['endpoint']), client(input['client'])),
        input,
    );
}

function devicePreview(input: Fields): Preview {
    return deviceAuthorization(input).preview(text(input['endpoint']), client(input['client']));
}

/** The revocation `input` gives. */
function revocation(input: Fields): Revocation {
    fields(input, [...POSTED, 'token']);
    let made = Revocation.of(secret(input['token']));
    for (const param of list(input['params'])) {
        const [what, name, value] = list(param).map(text);
        made =
            text(what) === 'token_type_hint'
                ? made.tokenTypeHint(text(name))
                : made.with(text(name), text(value));
    }
    return set(made, input);
}

function revocationRequest(input: Fields): unknown {
    return sent(revocation(input).request(text(input['endpoint']), client(input['client'])), input);
}

function revocationPreview(input: Fields): Preview {
    return revocation(input).preview(text(input['endpoint']), client(input['client']));
}

/**
 * What an answer that gave nothing names, as a vector writes it: an answer too long names the most
 * bytes of it that were read, too.
 */
function failed(error: unknown): unknown {
    if (!(error instanceof Failure)) {
        throw error;
    }
    const { kind, status, code, number, retryAfter } = error;
    return {
        failed: {
            kind,
            status: status ?? null,
            code: code ?? null,
            number: number ?? null,
            retry_after: retryAfter === undefined ? null : Number(wholeSeconds(retryAfter)),
            ...mostBytesPlaces(error),
        },
    };
}

function deviceRead(input: Fields): unknown {
    fields(input, ['status', 'headers', 'body', 'allowing_http']);
    try {
        const read = allowingHttp(input)
            ? Device.readAllowingHttp(response(input))
            : Device.read(response(input));
        return {
            device: {
                device_code: read.deviceCode.expose(),
                user_code: read.userCode.expose(),
                verification_uri: read.verificationUri,
                verification_uri_complete: read.verificationUriComplete?.expose() ?? null,
                expires_in: read.expiresIn,
                interval: read.interval,
            },
        };
    } catch (error) {
        return failed(error);
    }
}

function poll(input: Fields): unknown {
    fields(input, ['interval', 'steps']);
    const polling = Polling.every(
        input['interval'] === undefined ? INTERVAL : Number(input['interval']),
    );
    return list(input['steps']).map((value) => {
        const step = fields(value, ['status', 'headers', 'body', 'timed_out']);
        if (step['timed_out'] !== undefined) {
            return { wait: polling.timedOut() };
        }
        try {
            const token = polling.read(response(step));
            return token === undefined
                ? { wait: polling.interval }
                : { token: token.accessToken.expose() };
        } catch (error) {
            return failed(error);
        }
    });
}

function revocationRead(input: Fields): unknown {
    fields(input, ['status', 'headers', 'body']);
    try {
        Revocation.read(response(input));
        return { revoked: true };
    } catch (error) {
        return failed(error);
    }
}

function response(input: Fields): {
    status: number;
    headers: [string, string][];
    body: string | null;
} {
    return {
        status: Number(input['status']),
        headers: list(input['headers']).map((pair) => list(pair).map(text) as [string, string]),
        body: input['body'] === null ? null : text(input['body']),
    };
}

function token(input: Fields): unknown {
    fields(input, ['status', 'headers', 'body']);
    const read = Token.read(response(input));
    return {
        access_token: read.accessToken.expose(),
        token_type: read.tokenType ?? null,
        expires_in: read.expiresIn ?? null,
        refresh_token: read.refreshToken?.expose() ?? null,
        id_token: read.idToken?.expose() ?? null,
        scope: read.scope ?? null,
        issued_token_type: read.issuedTokenType ?? null,
    };
}

function refusal(input: Fields): unknown {
    fields(input, ['status', 'headers', 'body']);
    try {
        Token.read(response(input));
    } catch (failed) {
        const { kind, status, code, number, retryAfter } = failed as Failure;
        return {
            kind,
            status: status ?? null,
            code: code ?? null,
            number: number ?? null,
            retry_after: retryAfter === undefined ? null : Number(wholeSeconds(retryAfter)),
        };
    }
    throw new TypeError('a refusal was read as a token');
}

function held(input: Fields): unknown {
    fields(input, ['steps', 'margin', 'longest']);
    const holding = new Held({
        ...(input['margin'] === undefined ? {} : { margin: Number(input['margin']) }),
        ...(input['longest'] === undefined ? {} : { longest: Number(input['longest']) }),
    });
    return list(input['steps']).map((value) => {
        const step = fields(value, ['at', 'keep', 'current', 'keep_until']);
        const clock = new StoppedClock(new Date(text(step['at'])));
        if ('keep_until' in step) {
            holding.keepUntil(Secret.of('t'), new Date(text(step['keep_until'])));
            return holding.current(clock) !== undefined;
        }
        if (!('keep' in step)) {
            return holding.current(clock) !== undefined;
        }
        const lasts = step['keep'] === null ? '' : `,"expires_in":${Number(step['keep'])}`;
        const read = Token.read({ status: 200, headers: [], body: `{"access_token":"t"${lasts}}` });
        return holding.keep(read, clock);
    });
}

/** The times of a provider's keys a vector gives, in seconds. */
const TIMES = ['least', 'most', 'last', 'between'] as const;

/** The keys of the provider `input` gives, with its settings. */
function provider(input: Fields): ProviderKeys {
    fields(input, ['steps', 'jwks_uri', 'most_bytes', 'most_keys', ...TIMES]);
    const issuer = 'https://id.example';
    const uri = input['jwks_uri'] === undefined ? 'https://id.example/keys' : input['jwks_uri'];
    const metadata = Metadata.readAllowingHttp(
        { status: 200, headers: [], body: JSON.stringify({ issuer, jwks_uri: uri }) },
        issuer,
    );
    const count = (name: string, otherwise: number) => Number(input[name] ?? otherwise);
    const limits = new Limits();
    return new ProviderKeys(metadata, {
        ...Object.fromEntries(
            TIMES.filter((name) => input[name] !== undefined).map((name) => [
                name,
                Number(input[name]),
            ]),
        ),
        limits: new Limits(
            count('most_bytes', limits.mostBytes()),
            count('most_keys', limits.mostKeys()),
        ),
    });
}

/** A provider's keys asked for step by step, each step answered by its own `answer`. */
async function keys(input: Fields): Promise<unknown> {
    const kept = provider(input);
    const found: unknown[] = [];
    for (const value of list(input['steps'])) {
        const step = fields(value, ['at', 'alg', 'kid', 'answer']);
        const algorithm = fromJws(text(step['alg']));
        if (algorithm === undefined) {
            throw new Error('the vector names no algorithm');
        }
        let asked = false;
        const send = () => {
            asked = true;
            if ((step['answer'] ?? null) === null) {
                throw new Error('nothing answered');
            }
            return response(fields(step['answer'], ['status', 'headers', 'body']));
        };
        const clock = new StoppedClock(new Date(text(step['at'])));
        try {
            const set = await kept.key(send, clock, optional(step['kid']), algorithm);
            found.push({ asked, key: JSON.parse(set.only()?.toPublicJson() ?? 'null') as unknown });
        } catch (error) {
            if (!(error instanceof Failure)) {
                throw error;
            }
            found.push({ asked, failed: error.kind });
        }
    }
    return found;
}

async function assertion(input: Fields): Promise<unknown> {
    fields(input, [
        'issuer',
        'subject',
        'audience',
        'issued',
        'lasts',
        'algorithm',
        'id',
        'key_id',
        'claims',
        'order',
        'key',
    ]);
    let made = Assertion.of(
        text(input['issuer']),
        text(input['subject']),
        text(input['audience']),
        new Date(text(input['issued'])),
        Number(input['lasts']),
    );
    const id = optional(input['id']);
    if (id !== undefined) {
        made = made.id(id);
    }
    const keyId = optional(input['key_id']);
    if (keyId !== undefined) {
        made = made.keyId(keyId);
    }
    for (const claim of list(input['claims'])) {
        const [name, value] = list(claim).map(text);
        made = made.claim(text(name), text(value));
    }
    if (input['order'] !== undefined) {
        made = made.order(list(input['order']).map(text));
    }
    const algorithm = fromJws(text(input['algorithm']));
    if (algorithm === undefined) {
        throw new Error('the vector names no algorithm');
    }
    const signingInput = made.signingInput(algorithm);
    if (input['key'] === undefined) {
        return { signing_input: signingInput };
    }
    const signer = JwkSigner.of(Secret.of(JSON.stringify(input['key'])));
    return {
        signing_input: signingInput,
        assertion: (await made.sign(signer, algorithm)).expose(),
    };
}

function pkce(input: Fields): unknown {
    fields(input, ['bytes', 'verifier']);
    const verifier =
        input['bytes'] === undefined
            ? Verifier.of(secret(input['verifier']))
            : Verifier.fromBytes(Uint8Array.from(list(input['bytes']).map(Number)));
    return { verifier: verifier.secret.expose(), challenge: verifier.challenge() };
}

function state(input: Fields): State {
    return State.of(secret(input['state']));
}

function authorization(input: Fields): unknown {
    fields(input, [
        'endpoint',
        'client_id',
        'state',
        'verifier',
        'redirect_uri',
        'scope',
        'with',
        'allowing_http',
    ]);
    let made = Authorization.of(
        text(input['client_id']),
        state(input),
        Verifier.of(secret(input['verifier'])),
    );
    const uri = optional(input['redirect_uri']);
    if (uri !== undefined) {
        made = made.redirectUri(uri);
    }
    const scope = optional(input['scope']);
    if (scope !== undefined) {
        made = made.scope(scope);
    }
    for (const pair of list(input['with'])) {
        const [name, value] = list(pair).map(text);
        made = made.with(text(name), text(value));
    }
    if (allowingHttp(input)) {
        made = made.allowingHttp();
    }
    return made.url(text(input['endpoint'])).expose();
}

function returned(input: Fields): unknown {
    fields(input, ['url', 'state', 'issuer']);
    return callback(text(input['url']), state(input), optional(input['issuer'])).expose();
}

function discoveryUrl(input: Fields): unknown {
    fields(input, ['issuer', 'well_known', 'allowing_http']);
    const wellKnown =
        text(input['well_known']) === 'openid-configuration'
            ? WellKnown.OPENID_CONFIGURATION
            : WellKnown.OAUTH_AUTHORIZATION_SERVER;
    const issuer = text(input['issuer']);
    return allowingHttp(input) ? wellKnown.urlAllowingHttp(issuer) : wellKnown.url(issuer);
}

function discoveryRead(input: Fields): unknown {
    fields(input, ['issuer', 'status', 'body', 'allowing_http', 'endpoints']);
    const answered = {
        status: Number(input['status']),
        headers: [],
        body: input['body'] === null ? null : text(input['body']),
    };
    const issuer = text(input['issuer']);
    const endpoints =
        input['endpoints'] === undefined ? undefined : list(input['endpoints']).map(text);
    let metadata: Metadata;
    if (endpoints === undefined) {
        metadata = allowingHttp(input)
            ? Metadata.readAllowingHttp(answered, issuer)
            : Metadata.read(answered, issuer);
    } else {
        metadata = allowingHttp(input)
            ? Metadata.readEndpointsAllowingHttp(answered, issuer, endpoints)
            : Metadata.readEndpoints(answered, issuer, endpoints);
    }
    const named = <T>(names: readonly string[], of: (name: string) => T | undefined) =>
        Object.fromEntries(
            names.flatMap((name) => {
                const found = of(name);
                return found === undefined ? [] : [[name, found]];
            }),
        );
    return {
        issuer: metadata.issuer,
        endpoints: named(endpoints ?? ENDPOINTS, (name) => metadata.endpoint(name)),
        supported: named(LISTS, (name) => metadata.supported(name)),
        pkce: metadata.pkce(),
        iss_parameter: metadata.issParameter,
    };
}

/** The texts of the list `name` of `input`, where it has one. */
function listed(input: Fields, name: string): string[] | undefined {
    return input[name] === undefined ? undefined : list(input[name]).map(text);
}

/** The number `name` of `input`, as an option of that name, where it has one. */
function counted(input: Fields, name: string): object {
    return input[name] === undefined ? {} : { [name]: Number(input[name]) };
}

/** What is sent with, for a step that is given its own `answer`, and whether it was asked. */
class Service {
    asked = false;
    readonly #answer: unknown;

    constructor(answer: unknown) {
        this.#answer = answer ?? null;
    }

    readonly send = () => {
        this.asked = true;
        if (this.#answer === null) {
            throw new Error('nothing answered');
        }
        return response(fields(this.#answer, ['status', 'headers', 'body']));
    };
}

/** What came of a token `check` checks through `service`, as a vector writes it. */
async function told(service: Service, check: () => Promise<AccessToken>): Promise<unknown> {
    const seconds = (at: Date | undefined) => (at === undefined ? null : at.getTime() / 1000);
    try {
        const token = await check();
        return {
            asked: service.asked,
            token: {
                issuer: token.issuer ?? null,
                audiences: token.audiences,
                subject: token.subject ?? null,
                client_id: token.clientId ?? null,
                id: token.id ?? null,
                issued: seconds(token.issued),
                expires: seconds(token.expires),
                scopes: token.scopes,
                roles: token.roles,
                groups: token.groups,
                entitlements: token.entitlements,
            },
        };
    } catch (error) {
        if (!(error instanceof Refused)) {
            throw error;
        }
        const why = error.unchecked === undefined ? {} : { why: error.unchecked.kind };
        return { asked: service.asked, failed: error.kind, ...why };
    }
}

/** The keys of `issuer`, at its `/keys`. */
function keysOf(issuer: string): ProviderKeys {
    const document = JSON.stringify({ issuer, jwks_uri: `${issuer.replace(/\/$/, '')}/keys` });
    return new ProviderKeys(Metadata.read({ status: 200, headers: [], body: document }, issuer));
}

/** The form `value` says, where it says one. */
function formOf(value: unknown): TokenForm | undefined {
    if (value === undefined) {
        return undefined;
    }
    const given = fields(value, [
        'client',
        'told_by',
        'id',
        'scopes',
        'scopes_listed',
        'roles',
        'issuer',
        'never_for',
    ]);
    const tells = list(given['told_by']).map((one): Tell => {
        const { claim, text: said } = fields(one, ['claim', 'text', 'audience']);
        if (claim === undefined) {
            return 'audience';
        }
        return said === undefined
            ? { claim: text(claim) }
            : { claim: text(claim), text: text(said) };
    });
    const scopes = optional(given['scopes_listed'] ?? given['scopes']);
    const issuer = optional(given['issuer']);
    const roles = listed(given, 'roles');
    const id = given['id'];
    return TokenForm.plain(text(given['client']), tells, {
        ...(id === undefined ? {} : { id: id === null ? null : text(id) }),
        ...(scopes === undefined ? {} : { scopes }),
        listed: given['scopes_listed'] !== undefined,
        ...(roles === undefined ? {} : { roles }),
        ...(issuer === undefined ? {} : { issuer }),
        neverFor: listed(given, 'never_for') ?? [],
    });
}

/** The form of the vendor `input` names, for its first issuer. */
function vendorForm(input: Fields): TokenForm {
    switch (text(input['vendor'])) {
        case 'keycloak':
            return keycloak.tokenForm();
        case 'auth0':
            return auth0.tokenForm();
        case 'okta':
            return okta.tokenForm(text(list(input['issuers'])[0]));
        case 'microsoft':
            return microsoft.tokenForm(cloudOf(input), microsoft.Tenant.of(text(input['tenant'])));
        default:
            throw new TypeError(`no vendor ${text(input['vendor'])}`);
    }
}

/** The cloud `input` names. */
function cloudOf(input: Fields): microsoft.Cloud {
    return microsoft.Cloud.ALL.find((one) => one.name === input['cloud']) ?? microsoft.Cloud.PUBLIC;
}

/** What comes of the token of `input`, the first issuer writing its own as `form` says. */
async function access(input: Fields, form: TokenForm | undefined): Promise<unknown> {
    fields(input, [
        ...['issuers', 'audiences', 'algorithms', 'leeway', 'at', 'token', 'answer', 'form'],
        ...['vendor', 'cloud', 'tenant'],
    ]);
    const algorithms = list(input['algorithms']).map((name) => fromJws(text(name)));
    const api = new AccessTokens({
        issuers: list(input['issuers']).map((issuer, at) => {
            const keys = keysOf(text(issuer));
            return form === undefined || at > 0 ? keys : { keys, form };
        }),
        audiences: list(input['audiences']).map(text),
        algorithms: algorithms.filter((algorithm) => algorithm !== undefined),
        ...counted(input, 'leeway'),
    });
    const service = new Service(input['answer']);
    const clock = new StoppedClock(new Date(text(input['at'])));
    return await told(service, () => api.check(service.send, clock, verify, text(input['token'])));
}

async function introspectionRequest(input: Fields): Promise<unknown> {
    fields(input, ['endpoint', 'client', 'token', 'allowing_http']);
    const api = new Introspector(text(input['endpoint']), client(input['client']), {
        allowingHttp: allowingHttp(input),
    });
    const asked: HttpRequest[] = [];
    const send = (request: HttpRequest) => {
        asked.push(request);
        return { status: 200, headers: [], body: '{"active":true}' };
    };
    await api.check(send, new StoppedClock(new Date(0)), text(input['token']));
    const [request] = asked;
    if (request === undefined) {
        throw new Error('no request was sent');
    }
    return sent(request, input);
}

async function introspectionCheck(input: Fields): Promise<unknown> {
    fields(input, ['steps', 'issuer', 'audiences', 'prefixes', 'leeway', 'keep', 'keep_refused']);
    const issuer = optional(input['issuer']);
    const api = new Introspector(
        'https://id.example/introspect',
        Client.basic('notes-api', Secret.of('s3cr3t')),
        {
            ...(issuer === undefined ? {} : { issuer }),
            audiences: listed(input, 'audiences') ?? [],
            prefixes: listed(input, 'prefixes') ?? [],
            ...counted(input, 'leeway'),
            ...counted(input, 'keep'),
            ...(input['keep_refused'] === undefined
                ? {}
                : { keepRefused: Number(input['keep_refused']) }),
        },
    );
    const found: unknown[] = [];
    for (const value of list(input['steps'])) {
        const step = fields(value, ['at', 'token', 'answer']);
        const service = new Service(step['answer']);
        const clock = new StoppedClock(new Date(text(step['at'])));
        found.push(await told(service, () => api.check(service.send, clock, text(step['token']))));
    }
    return found;
}

function resourceWrite(input: Fields): unknown {
    fields(input, [
        'resource',
        'authorization_servers',
        'scopes',
        'bearer_methods',
        'name',
        'allowing_http',
    ]);
    const api = ProtectedResource.of(text(input['resource']), {
        issuers: listed(input, 'authorization_servers'),
        scopes: listed(input, 'scopes'),
        methods: listed(input, 'bearer_methods'),
        name: optional(input['name']),
        allowingHttp: allowingHttp(input),
    });
    return { url: api.metadataUrl, document: api.document() };
}

function resourceRead(input: Fields): unknown {
    fields(input, ['resource', 'status', 'body', 'allowing_http']);
    const answered = response({ ...input, headers: [] });
    const resource = text(input['resource']);
    const api = allowingHttp(input)
        ? ProtectedResource.readAllowingHttp(answered, resource)
        : ProtectedResource.read(answered, resource);
    return {
        resource: api.resource,
        authorization_servers: api.issuers,
        scopes: api.scopes,
        bearer_methods: api.methods ?? null,
        name: api.name ?? null,
    };
}

function challenge(input: Fields): unknown {
    fields(input, ['realm', 'fault', 'refused', 'scopes', 'resource']);
    const refused = optional(input['refused']);
    const fault =
        refused === undefined
            ? (optional(input['fault']) as BearerFault | undefined)
            : new Refused(refused as 'expired').fault;
    const resource = optional(input['resource']);
    const header = bearerChallenge({
        realm: optional(input['realm']),
        fault,
        scopes: listed(input, 'scopes'),
        resource: resource === undefined ? undefined : ProtectedResource.of(resource),
    });
    return { status: bearerStatus(fault), header };
}

function endpoints(input: Fields): unknown {
    fields(input, ['cloud', 'tenant']);
    const cloud = cloudOf(input);
    const of = microsoft.Tenant.of(text(input['tenant']));
    return {
        login: cloud.login(),
        graph: cloud.graph(),
        federation_audience: cloud.federationAudience(),
        token: cloud.tokenUrl(of),
        authorize: cloud.authorizeUrl(of),
        openid_configuration: cloud.openidConfiguration(of),
        issuer: cloud.issuer(of) ?? null,
    };
}

function tenant(input: Fields): unknown {
    fields(input, ['tenant']);
    const of = microsoft.Tenant.of(text(input['tenant']));
    return { kind: of.kind, one: of.isOne() };
}

function scope(input: Fields): unknown {
    fields(input, ['resource']);
    return microsoft.defaultScope(text(input['resource']));
}

function table(input: Fields): unknown {
    fields(input, []);
    return {
        token_url: google.TOKEN_URL,
        issuer: google.ISSUER,
        id_token_issuers: google.ID_TOKEN_ISSUERS,
        lifetime: google.LIFETIME,
        sts_token_url: google.STS_TOKEN_URL,
        openid_configuration: WellKnown.OPENID_CONFIGURATION.url(google.ISSUER),
    };
}

function audience(input: Fields): unknown {
    fields(input, ['provider']);
    return google.workloadAudience(text(input['provider']));
}

function forgeEndpoints(input: Fields): unknown {
    fields(input, ['forge', 'base']);
    const named = text(input['forge']) as forge.Forge;
    const base = optional(input['base']);
    const instance =
        base === undefined ? forge.Instance.public(named) : forge.Instance.at(named, base);
    return {
        base: instance.base,
        authorize: instance.authorizeUrl(),
        token: instance.tokenUrl(),
        issuer: instance.issuer() ?? null,
        device: instance.deviceAuthorizationUrl() ?? null,
        revocation: instance.revocationUrl() ?? null,
        token_info: instance.tokenInfoUrl() ?? null,
    };
}

function tokenInfoRequest(input: Fields): unknown {
    fields(input, ['endpoint', 'token']);
    return sent(forge.TokenInfo.request(text(input['endpoint']), secret(input['token'])), input);
}

function tokenInfoRead(input: Fields): unknown {
    fields(input, ['status', 'headers', 'body']);
    try {
        const info = forge.TokenInfo.read(response(input));
        return {
            owner: info.owner ?? null,
            scopes: info.scopes,
            expires_in: info.expiresIn ?? null,
            application: info.application ?? null,
            created: info.created?.toISOString().replace('.000Z', 'Z') ?? null,
        };
    } catch (error) {
        return failed(error);
    }
}
