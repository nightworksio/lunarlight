// The run's own OIDC ID token, from what its CI hands the job, as the Rust crate has it.

import { longerThan, textOf } from '@nightworksio/lunarlight-bytes';
import { fromBase64url } from '@nightworksio/lunarlight-crypto';
import {
    Base,
    CallError,
    type Flow,
    type HttpError,
    type HttpRequest,
    type HttpResponse,
    JSON_TYPE,
    type Step,
    jsonBodyOf,
    percentEncode,
} from '@nightworksio/lunarlight-http';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import {
    AZURE_ACCESS_TOKEN,
    AZURE_API_VERSION,
    AZURE_REQUEST_URL,
    AZURE_SERVICE_CONNECTION,
    BITBUCKET_TOKEN,
    CIRCLECI_TOKENS,
    GITHUB_REQUEST_TOKEN,
    GITHUB_REQUEST_URL,
    MOST_ID_TOKEN_ANSWER_BYTES,
    MOST_ID_TOKEN_BYTES,
} from './bounds.ts';
import { type Ci, type Variables, detect, variable } from './ci.ts';
import { IdTokenError } from './error.ts';

/**
 * What the caller asks of the token: the audience it is meant for, and where a CI leaves the choice
 * to the job, the variable it is in or the service connection it is for.
 */
export interface Ask {
    /**
     * The audience the token is meant for. GitHub Actions is asked for it; every other CI's audience
     * is set where the token is made, so a token it holds is checked to name it.
     */
    readonly audience?: string;
    /**
     * The variable that holds the token, on any CI: GitLab CI's, which a job's `id_tokens` names,
     * or one a job sets by its own means. Nothing is asked where it is given.
     */
    readonly variable?: string;
    /** The service connection Azure Pipelines makes the token for, in place of the one its task names. */
    readonly serviceConnection?: string;
}

/**
 * The run's ID token, held in a variable, or the request that asks its CI for one: a variable the
 * caller names first, then GitHub Actions' request (Forgejo's and Gitea's where their runner sets
 * the same variables), CircleCI's and Bitbucket Pipelines' variables, and Azure Pipelines' request.
 *
 * @throws IdTokenError where no CI here runs the job, its CI hands no token in a way read here, the
 *   caller has to name the variable or the service connection, the variable is not set, the
 *   variables a request is made of are not, or the URL to ask is not https; and for a token held, as
 *   {@link Asking.read} checks one
 */
export function idToken(variables: Variables, ask: Ask = {}): Secret | Asking {
    const ci = detect(variables);
    if (ci === undefined) {
        throw new IdTokenError('no_ci');
    }
    if (ask.variable !== undefined) {
        return held(variables, [ask.variable], ask, ci);
    }
    switch (ci) {
        case 'github_actions':
        case 'forgejo_actions':
        case 'gitea_actions':
            return github(variables, ask, ci);
        case 'gitlab_ci':
            throw new IdTokenError('unnamed', ci);
        case 'circleci':
            return held(variables, CIRCLECI_TOKENS, ask, ci);
        case 'bitbucket_pipelines':
            return held(variables, [BITBUCKET_TOKEN], ask, ci);
        case 'azure_pipelines':
            return azure(variables, ask);
        default:
            throw new IdTokenError('unsupported', ci);
    }
}

/** The token the first of `names` that is set holds. */
function held(variables: Variables, names: readonly string[], ask: Ask, ci: Ci): Secret {
    for (const name of names) {
        const token = variable(variables, name);
        if (token !== undefined) {
            return checked(token, ask.audience, ci);
        }
    }
    throw new IdTokenError('not_set', ci);
}

/** GitHub's request: a `GET` of its URL with the audience as its query's next parameter, as the runner's toolkit asks. */
function github(variables: Variables, ask: Ask, ci: Ci): Asking {
    const url = variable(variables, GITHUB_REQUEST_URL);
    const token = variable(variables, GITHUB_REQUEST_TOKEN);
    if (url === undefined || token === undefined) {
        throw new IdTokenError('not_granted', ci);
    }
    const asked =
        ask.audience === undefined
            ? endpoint(url, ci)
            : parameter(endpoint(url, ci), 'audience', ask.audience);
    const request: HttpRequest = {
        method: 'GET',
        url: SecretText.of(Secret.of(asked)),
        headers: [['Accept', SecretText.of(JSON_TYPE)], bearer(token)],
        body: undefined,
        mostBytes: MOST_ID_TOKEN_ANSWER_BYTES,
    };
    return new Asking(request, 'value', ask.audience, ci);
}

/**
 * Azure's request: a `POST` of its URL for the service connection whose federated credential the
 * token is for, carrying the job's access token. Azure makes every token for the audience its
 * federation takes, which the token read is checked to name where one is asked.
 */
function azure(variables: Variables, ask: Ask): Asking {
    const ci = 'azure_pipelines';
    const url = variable(variables, AZURE_REQUEST_URL);
    const token = variable(variables, AZURE_ACCESS_TOKEN);
    if (url === undefined || token === undefined) {
        throw new IdTokenError('not_granted', ci);
    }
    const connection = ask.serviceConnection ?? variable(variables, AZURE_SERVICE_CONNECTION);
    if (connection === undefined) {
        throw new IdTokenError('unnamed', ci);
    }
    const versioned = parameter(endpoint(url, ci), 'api-version', AZURE_API_VERSION);
    const json = SecretText.of(JSON_TYPE);
    const request: HttpRequest = {
        method: 'POST',
        url: SecretText.of(Secret.of(parameter(versioned, 'serviceConnectionId', connection))),
        headers: [['Content-Type', json], ['Accept', json], bearer(token)],
        body: undefined,
        mostBytes: MOST_ID_TOKEN_ANSWER_BYTES,
    };
    return new Asking(request, 'oidcToken', ask.audience, ci);
}

function bearer(token: string): readonly [string, SecretText] {
    return ['Authorization', SecretText.of('Bearer ').thenSecret(Secret.of(token))];
}

/** `url` as an endpoint a token may be sent to: `https`, or plain `http` to this machine alone. */
function endpoint(url: string, ci: Ci): string {
    try {
        return Base.endpoint(url, 'loopback').toString();
    } catch {
        // `Base` refuses with a `BaseError` alone.
        throw new IdTokenError('address', ci);
    }
}

/** `url` with `name=value` as its query's next parameter, or as its query where it has none. */
function parameter(url: string, name: string, value: string): string {
    return `${url}${url.includes('?') ? '&' : '?'}${name}=${percentEncode(value)}`;
}

/**
 * The request for the run's ID token, and how its answer is read: a flow of one request, so the
 * http package's `run` sends it through any client. Its URL and its bearer token are secrets, which
 * printing the request does not show.
 */
export class Asking implements Flow<Secret> {
    /** The request to send. */
    readonly request: HttpRequest;
    /** The CI that is asked. */
    readonly ci: Ci;
    /** The field of the answer the token is under: GitHub's `value`, Azure's `oidcToken`. */
    readonly #field: string;
    /** The audience asked, which the token is checked to name. */
    readonly #audience: string | undefined;

    /** @internal */
    constructor(request: HttpRequest, field: string, audience: string | undefined, ci: Ci) {
        this.request = request;
        this.#field = field;
        this.#audience = audience;
        this.ci = ci;
    }

    start(): HttpRequest {
        return this.request;
    }

    answer(response: HttpResponse): Step<Secret> {
        return { act: 'done', found: this.read(response) };
    }

    /**
     * The token `response` answers.
     *
     * @throws IdTokenError `refused` where the status is no success, quoting what the CI said
     *   withheld; `too_long` where the answer is longer than is read; `unanswered` where it is not
     *   JSON with the token as text where the CI writes it; and `unreadable` or `audience` as the
     *   token is checked
     */
    read(response: HttpResponse): Secret {
        let body: Uint8Array | string;
        try {
            body = jsonBodyOf(response, 'lenient');
        } catch (error) {
            throw new IdTokenError(called(error as CallError), this.ci, error as CallError);
        }
        const token = member(object(typeof body === 'string' ? body : textOf(body)), this.#field);
        if (typeof token !== 'string' || token === '') {
            throw new IdTokenError('unanswered', this.ci);
        }
        return checked(token, this.#audience, this.ci);
    }
}

/** What a call that read no token comes to. */
function called(call: CallError): 'too_long' | 'unanswered' | 'refused' {
    switch (call.kind) {
        case 'too_long':
            return 'too_long';
        case 'not_json':
            return 'unanswered';
        default:
            return 'refused';
    }
}

/** Nothing answered the request for the run's ID token, as `error` says. */
export function unreachable(error: HttpError): IdTokenError {
    return new IdTokenError('unreachable', undefined, error);
}

/**
 * `token` as the run's ID token, where it is a JWT of at most {@link MOST_ID_TOKEN_BYTES} whose
 * claims are a JSON object, meant for `audience` where one is asked. Its signature is the party's
 * that takes it to check, against the CI's keys.
 */
function checked(token: string, audience: string | undefined, ci: Ci): Secret {
    const claims = longerThan(token, MOST_ID_TOKEN_BYTES) ? undefined : claimsOf(token);
    if (claims === undefined) {
        throw new IdTokenError('unreadable', ci);
    }
    if (audience !== undefined) {
        const named = member(claims, 'aud');
        const meant =
            typeof named === 'string'
                ? named === audience
                : Array.isArray(named) && named.includes(audience);
        if (!meant) {
            throw new IdTokenError('audience', ci);
        }
    }
    return Secret.named("the run's ID token", token);
}

/**
 * The claims of `token`, where it is a compact JWS of three parts in base64url without padding,
 * whose header and claims are JSON objects and whose signature is not empty.
 */
function claimsOf(token: string): object | undefined {
    const parts = token.split('.');
    if (parts.length !== 3 || parts[2] === '' || fromBase64url(parts[2] ?? '') === undefined) {
        return undefined;
    }
    const decoded = (part: string) => {
        const bytes = fromBase64url(part);
        return object(bytes === undefined ? undefined : textOf(bytes));
    };
    return decoded(parts[0] ?? '') === undefined ? undefined : decoded(parts[1] ?? '');
}

/** The object `json` holds, where it holds one. */
function object(json: string | undefined): object | undefined {
    if (json === undefined) {
        return undefined;
    }
    try {
        const value = JSON.parse(json) as unknown;
        return typeof value === 'object' && value !== null && !Array.isArray(value)
            ? value
            : undefined;
    } catch {
        return undefined;
    }
}

/** The member `name` of `value`, where it is an object that has one of its own. */
function member(value: object | undefined, name: string): unknown {
    return value !== undefined && Object.hasOwn(value, name)
        ? (value as Record<string, unknown>)[name]
        : undefined;
}
