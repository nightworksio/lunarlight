// The source of a GitHub App's installation tokens: each made by the app's private key as the one
// before nears its end.
//
// It holds a private key, and every token an app has comes of one. So:
//
// - The key is a `PrivateKey`, and the JWT and each token a `Secret`: no string, no JSON, no
//   inspector and no error shows one. What GitHub says of a refusal is kept with anything that
//   reads as a credential withheld.
// - The JWT and each token are bound to the host of the API they are of. A request that carries one
//   to another host is refused before it is sent, and a client that follows redirects follows none
//   with one to another.
// - The key is used where a token is made and nowhere else, and never handed on: the signer is asked
//   for a signature.
//
// GitHub names each of these requests, and how long a JWT and a token last:
// <https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-json-web-token-jwt-for-a-github-app>,
// <https://docs.github.com/en/rest/apps/apps#create-an-installation-access-token-for-an-app>.

import { CryptoError, type PrivateKey, type Sign, fits } from '@nightworksio/lunarlight-crypto';
import { Base, type Send, hostAndPort } from '@nightworksio/lunarlight-http';
import { Bound, inspectedAs } from '@nightworksio/lunarlight-secret';

import type { Api } from './api.ts';
import { type App, type InstallationToken, type Installed, Narrowing } from './app.ts';
import { ForgeError } from './error.ts';
import { Token } from './forge.ts';
import { Moment } from './moment.ts';
import { Lent, type Now, type Tokens } from './tokens.ts';

/** What a `Minting` holds. */
interface Made {
    readonly api: Api;
    readonly app: App;
    readonly key: PrivateKey;
    readonly installed: Installed;
    readonly narrowing: Narrowing;
    /** The API's host, the one the JWT and each token may go to. */
    readonly bound: Bound;
}

/** What is shown of how an app's tokens are made. */
interface Shown {
    readonly issuer: string;
    readonly installed: Installed;
    readonly base: string;
}

/** `of`, with no key. */
function shown({ api, app, installed }: Made): Shown {
    return { issuer: app.issuer(), installed, base: api.base() };
}

/** What a secret bound to the host of `base` may go to, and over plain `http` where the base is. */
function bound(base: string): Bound {
    // An API is made at a base `Base.new` takes, whose origin is a scheme and an authority.
    const [scheme, authority] = Base.new(base, 'allowed').origin().split('://') as [string, string];
    let host: Bound;
    try {
        host = Bound.of([hostAndPort(authority)[0]]);
    } catch {
        throw new ForgeError('bad_url');
    }
    return scheme === 'http' ? host.overPlain() : host;
}

/**
 * How a GitHub App's installation tokens are made: which app, its private key, which installation,
 * and what each token is narrowed to. `Api.minting` makes one, and {@link Minting.through} makes the
 * source of tokens of it. Its JSON shows no key.
 */
export class Minting {
    readonly #of: Made;

    private constructor(of: Made) {
        this.#of = of;
    }

    /**
     * How the tokens of the installation `installed` names are made, as `Api.minting` says.
     *
     * @internal
     */
    static of(api: Api, app: App, key: PrivateKey, installed: Installed): Minting {
        api.installation(installed);
        if (app.issuer() === '') {
            throw new ForgeError('empty');
        }
        if (!fits('RsaPkcs1Sha256', key.kind())) {
            throw new ForgeError('unsigned', {
                crypto: new CryptoError('wrong_key', key.name(), 'RsaPkcs1Sha256'),
            });
        }
        const narrowing = new Narrowing();
        return new Minting({ api, app, key, installed, narrowing, bound: bound(api.base()) });
    }

    /**
     * The same, each token reaching no more than `narrowing` names, in place of all the installation
     * reaches with all its permissions.
     *
     * @throws {ForgeError} as `Api.installationToken` refuses a narrowing
     */
    narrowed(narrowing: Narrowing): Minting {
        narrowing.body();
        return new Minting({ ...this.#of, narrowing });
    }

    /**
     * The source of the tokens, each asked for through `send`, by a JWT `signer` signs at the time
     * `clock` tells.
     */
    through(send: Send, signer: Sign, clock: Now): InstallationTokens {
        return new InstallationTokens(this.#of, [send, signer, clock]);
    }

    /** Which app, where it is installed and where it is asked, with no key. */
    toJSON(): Shown {
        return shown(this.#of);
    }
}

inspectedAs(Minting, 'Minting', (one) => one.toJSON());

/**
 * The tokens of a GitHub App's installation: a {@link Tokens} source that signs the app's JWT, looks
 * the installation up, and asks GitHub for a token of it, each time it is asked.
 *
 * It keeps no token. The `Renewing` sender it is handed to does, asks for the next shortly before one
 * ends, once however many requests need it, and once more where GitHub refuses one before its time.
 *
 * The installation's id is looked up once and kept. Where GitHub has no installation of that id any
 * more, as where the app was taken off an account and installed again, it is looked up anew, once.
 *
 * A token GitHub made that reaches more than it was narrowed to is revoked and not lent, as
 * `no_token`: an app that asks to read is never handed what may write.
 *
 * A token is bound to the API's host, where a `Renewing` sender sends it. What is asked of another
 * host of GitHub's, such as a clone, takes a token of its own, as `Api.installationToken` makes one.
 * Its JSON shows no key and no token.
 */
export class InstallationTokens implements Tokens {
    readonly #of: Made;
    readonly #send: Send;
    readonly #signer: Sign;
    readonly #clock: Now;
    /** The id of the installation, once it was looked up. */
    #installation: number | undefined;

    /** @internal */
    constructor(of: Made, through: readonly [Send, Sign, Now]) {
        this.#of = of;
        [this.#send, this.#signer, this.#clock] = through;
    }

    /**
     * @throws {ForgeError} `unsigned` where the signer does not sign with the key; `missing` where
     *   the app is not installed there; `no_token` where GitHub's token is none, or reaches more
     *   than it was narrowed to; and as GitHub refuses a request
     */
    async token(): Promise<Lent> {
        const { api, narrowing, bound: to } = this.#of;
        const made = await this.#made();
        const token = Token.access(made.token().boundTo(to));
        if (made.within(narrowing)) {
            return Lent.until(token, made.expires());
        }
        try {
            await api.token(token).revokeInstallationToken().run(this.#send);
        } catch {
            // It ends by itself within the hour where it is not revoked here.
        }
        throw new ForgeError('no_token');
    }

    /** How its tokens are made, with no key. */
    toJSON(): Shown {
        return shown(this.#of);
    }

    /** A token GitHub made, of the installation as it is known or looked up. */
    async #made(): Promise<InstallationToken> {
        const { api, app, key, installed, narrowing, bound: to } = this.#of;
        const jwt = await app.sign(this.#signer, key, Moment.of(this.#clock.now()));
        const asserted = api.token(Token.access(jwt.boundTo(to)));
        const asked = (id: number): Promise<InstallationToken> =>
            asserted.installationToken(id, narrowing).run(this.#send);
        if ('id' in installed) {
            return asked(installed.id);
        }
        const known = this.#installation;
        if (known !== undefined) {
            try {
                return await asked(known);
            } catch (error) {
                if (!(error instanceof ForgeError) || error.status !== 404) {
                    throw error;
                }
            }
        }
        const found = await asserted.installation(installed).run(this.#send);
        if (found === undefined) {
            throw new ForgeError('missing');
        }
        this.#installation = found.id();
        return asked(found.id());
    }
}

inspectedAs(InstallationTokens, 'InstallationTokens', (one) => one.toJSON());
