// What this package answers for a vector of `vectors/oauth/`, here and inside workerd, as the Rust
// crate's `tests/vectors.rs` describes them. The first directories of a case say what it does, so
// each input is handed over with its case's path as `case`.

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { fromJws } from '@nightworksio/lunarlight-crypto';
import { exposedBody } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { wholeSeconds } from '@nightworksio/lunarlight-units';

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import type { Vector } from '../../tools/vectors.ts';
import {
    Assertion,
    Authorization,
    Client,
    ENDPOINTS,
    type Encoding,
    Exchange,
    Failure,
    Grant,
    Held,
    JwkSigner,
    LISTS,
    Metadata,
    State,
    Token,
    Verifier,
    WellKnown,
    callback,
} from '../src/index.ts';
import { google, microsoft } from '../src/vendors.ts';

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
    ['assertion/', assertion],
    ['pkce/', pkce],
    ['authorization/', authorization],
    ['callback/', returned],
    ['discovery/url/', discoveryUrl],
    ['discovery/read/', discoveryRead],
    ['vendors/microsoft/endpoints/', endpoints],
    ['vendors/microsoft/tenant/', tenant],
    ['vendors/microsoft/scope/', scope],
    ['vendors/google/table/', table],
    ['vendors/google/audience/', audience],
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
    const given = fields(value, ['proof', 'id', 'secret', 'assertion']);
    switch (text(given['proof'])) {
        case 'public':
            return Client.public(text(given['id']));
        case 'unnamed':
            return Client.unnamed();
        case 'basic':
            return Client.basic(text(given['id']), secret(given['secret']));
        case 'post':
            return Client.post(text(given['id']), secret(given['secret']));
        default:
            return Client.assertion(optional(given['id']), secret(given['assertion']));
    }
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
    if (allowingHttp(input)) {
        made = made.allowingHttp();
    }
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
    made = settings(made, input);
    if (input['again'] !== undefined) {
        made = settings(made, fields(input['again'], ['order', 'encoding', 'within', 'agent']));
    }
    return made;
}

function request(input: Fields): unknown {
    const sent = given(input).request(text(input['endpoint']), client(input['client']));
    return {
        method: sent.method,
        url: sent.url.expose(),
        headers: sent.headers.map(([name, value]) => [name, value.expose()]),
        body: exposedBody(sent),
        ...(input['within'] === undefined ? {} : { most: sent.mostBytes }),
    };
}

function preview(input: Fields): unknown {
    return given(input).preview(text(input['endpoint']), client(input['client']));
}

/** `made` with the order, the encoding, the bound and the agent `input` gives, each where it gives one. */
function settings(made: Grant, input: Fields): Grant {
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
    fields(input, ['issuer', 'status', 'body', 'allowing_http']);
    const answered = {
        status: Number(input['status']),
        headers: [],
        body: input['body'] === null ? null : text(input['body']),
    };
    const issuer = text(input['issuer']);
    const metadata = allowingHttp(input)
        ? Metadata.readAllowingHttp(answered, issuer)
        : Metadata.read(answered, issuer);
    const named = <T>(names: readonly string[], of: (name: string) => T | undefined) =>
        Object.fromEntries(
            names.flatMap((name) => {
                const found = of(name);
                return found === undefined ? [] : [[name, found]];
            }),
        );
    return {
        issuer: metadata.issuer,
        endpoints: named(ENDPOINTS, (name) => metadata.endpoint(name)),
        supported: named(LISTS, (name) => metadata.supported(name)),
        pkce: metadata.pkce(),
        iss_parameter: metadata.issParameter,
    };
}

function endpoints(input: Fields): unknown {
    fields(input, ['cloud', 'tenant']);
    const cloud =
        microsoft.Cloud.ALL.find((one) => one.name === input['cloud']) ?? microsoft.Cloud.PUBLIC;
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
