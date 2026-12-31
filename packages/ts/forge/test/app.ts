// What this package answers for a vector of `vectors/forge/app/`: an app's JWT, and the
// installation token it is narrowed to and looked up by.

import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import { PrivateKey, type Sign } from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, list, number, text } from '../../tools/vectors.ts';
import {
    App,
    type Flow,
    InstallationToken,
    type Installed,
    Moment,
    Narrowing,
    type Repository,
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

/** An app's JWT, as `app/jwt/…` writes it. */
export async function jwt(input: Fields): Promise<unknown> {
    let app = App.of(text(input['issuer']));
    if (input['lasts'] !== undefined) {
        app = app.lasting(number(input['lasts']));
    }
    const moment = Moment.parse(text(input['at']));
    const der = fromBase64(text(fields(input['key'], ['pkcs1'])['pkcs1']));
    if (moment === undefined || der === undefined) {
        throw new TypeError('no moment, or no key');
    }
    const key = PrivateKey.fromPkcs1(SecretBytes.of(der));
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
    let narrowing = new Narrowing();
    for (const name of list(repositories)) {
        narrowing = narrowing.repository(text(name));
    }
    for (const id of list(repository_ids)) {
        narrowing = narrowing.repositoryId(number(id));
    }
    for (const pair of list(permissions)) {
        const [name, level] = list(pair).map(text);
        narrowing = narrowing.permission(name ?? '', level ?? '');
    }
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
