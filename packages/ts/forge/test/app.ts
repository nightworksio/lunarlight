// What this package answers for a vector of `vectors/forge/app/`: an app's JWT, and the
// installation token it is narrowed to and looked up by.

import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import { exposedBody } from '@nightworksio/lunarlight-http';
import { PrivateKey, type Sign } from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, list, number, text } from '../../tools/vectors.ts';
import {
    Api,
    App,
    type Flow,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    InstallationToken,
    type Installed,
    Moment,
    Narrowing,
    type Repository,
    headerIn,
} from '../src/index.ts';

/**
 * RS256 as WebCrypto makes it, which every host the vectors run in has: the one algorithm an app's
 * JWT is signed under, with the private key the vector names.
 */
const sign: Sign = async (_, key, message) => {
    const pkcs8 = (key as PrivateKey).exposePkcs8();
    const rs256 = { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' };
    const imported = await crypto.subtle.importKey('pkcs8', pkcs8, rs256, false, ['sign']);
    return new Uint8Array(await crypto.subtle.sign(rs256, imported, message));
};

/** The time and the private key a case names. */
function named(input: Fields): readonly [Moment, PrivateKey] {
    const moment = Moment.parse(text(input['at']));
    const der = fromBase64(text(fields(input['key'], ['pkcs1'])['pkcs1']));
    if (moment === undefined || der === undefined) {
        throw new TypeError('no moment, or no key');
    }
    return [moment, PrivateKey.fromPkcs1(SecretBytes.of(der))];
}

/** The JSON `request` sends, or nothing where it sends none. */
function bodyIn(request: HttpRequest): unknown {
    const body = exposedBody(request);
    return typeof body === 'string' ? (JSON.parse(body) as unknown) : null;
}

/** The bearer token `request` carries. */
function bearer(request: HttpRequest): string {
    return (headerIn(request, 'Authorization')?.expose() ?? '').replace(/^Bearer /u, '');
}

/**
 * What the source of an app's tokens lends, and what it asks over `answers`, as `app/minted/…`
 * writes them.
 */
export async function minted(input: Fields, answers: HttpResponse[]): Promise<unknown> {
    const [moment, key] = named(input);
    const app = App.of(text(input['issuer']));
    const asserted = (await app.sign(sign, key, moment)).expose();
    const of = fields(input['minting'], ['installed', 'repositories', 'permissions', 'times']);
    const sent: HttpRequest[] = [];
    const send = (request: HttpRequest): Promise<HttpResponse> => {
        sent.push(request);
        const next = answers.shift();
        return next === undefined
            ? Promise.reject(new TypeError('the source asked for more than was answered'))
            : Promise.resolve(next);
    };
    const tokens = Api.github()
        .minting(app, key, installed(of['installed']))
        .narrowed(narrowingOf(of['repositories'], undefined, of['permissions']))
        .through(send, sign, { now: () => moment.toDate() });
    const lent: unknown[] = [];
    for (let times = number(of['times']); times > 0; times -= 1) {
        try {
            const one = await tokens.token();
            lent.push({ token: one.token().secret.expose(), ends: one.ends()?.toString() ?? null });
        } catch (error) {
            if (!(error instanceof ForgeError)) {
                throw error;
            }
            lent.push({ error: error.kind });
        }
    }
    if (answers.length > 0) {
        throw new TypeError('the source asked for less than was answered');
    }
    const asked = sent.map((request) => {
        const token = bearer(request);
        return {
            method: request.method,
            url: request.url.expose(),
            body: bodyIn(request),
            by: token === asserted ? 'app' : token,
        };
    });
    return { lent, asked };
}

/** An app's JWT, as `app/jwt/…` writes it. */
export async function jwt(input: Fields): Promise<unknown> {
    let app = App.of(text(input['issuer']));
    if (input['lasts'] !== undefined) {
        app = app.lasting(number(input['lasts']));
    }
    const [moment, key] = named(input);
    const signingInput = app.signingInput(moment);
    const signed = await app.sign(sign, key, moment);
    return { signing_input: signingInput, jwt: signed.expose() };
}

/** An installation token the flow found, with what it was asked to be narrowed to. */
export class Narrowed {
    readonly token: InstallationToken;
    readonly narrowing: Narrowing;

    constructor(token: InstallationToken, narrowing: Narrowing) {
        this.token = token;
        this.narrowing = narrowing;
    }
}

/** The flow that asks for an installation token, which finds it with what it was narrowed to. */
export function minting(asked: Repository, value: unknown): Flow<unknown> {
    const { installation, repositories, repository_ids, permissions } = fields(value, [
        'installation',
        'repositories',
        'repository_ids',
        'permissions',
    ]);
    const narrowing = narrowingOf(repositories, repository_ids, permissions);
    const flow = asked.api().installationToken(number(installation), narrowing);
    return {
        start: () => flow.start(),
        answer: (response) => {
            const step = flow.answer(response);
            return step.act === 'done'
                ? { act: 'done', found: new Narrowed(step.found, narrowing) }
                : step;
        },
    };
}

/** What a token is narrowed to, each part as a case lists it, left out where it names none. */
function narrowingOf(repositories: unknown, ids: unknown, permissions: unknown): Narrowing {
    let narrowing = new Narrowing();
    for (const name of list(repositories)) {
        narrowing = narrowing.repository(text(name));
    }
    for (const id of list(ids)) {
        narrowing = narrowing.repositoryId(number(id));
    }
    for (const pair of list(permissions)) {
        const [name, level] = list(pair).map(text);
        narrowing = narrowing.permission(name ?? '', level ?? '');
    }
    return narrowing;
}

/** Where the installation `value` names is looked up. */
export function installed(value: unknown): Installed {
    const { id, repository, organization, user, owner } = fields(value, [
        'id',
        'repository',
        'organization',
        'user',
        'owner',
    ]);
    if (id !== undefined) {
        return { id: number(id) };
    }
    if (repository !== undefined) {
        return { repository: text(repository) };
    }
    if (organization !== undefined) {
        return { organization: text(organization) };
    }
    return user === undefined ? { owner: text(owner) } : { user: text(user) };
}
