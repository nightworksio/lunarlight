// Where GitHub, GitLab and Forgejo are asked for a sign-in, on their public hosts and on an instance
// of one's own.
//
// An `Instance` is a forge at a host, and names the endpoint a browser is sent to and the one a code
// is exchanged at. What a sign-in asks for there is the caller's: the scopes that read whose account
// a token is are what `identityScopes` of `@nightworksio/lunarlight-forge-admin` answers for the
// same forge, and its `identity` reads the account with the token.
//
// What each forge does, as its own documentation says:
//
// | | GitHub | GitLab | Forgejo |
// |---|---|---|---|
// | PKCE by `S256` | yes, but on an Enterprise Server | yes | yes |
// | The client's secret | in the body | in the body or in Basic, not both | in the body or in Basic |
// | JSON answered | only where `Accept` asks | always | always |
// | A token lasts | 8 hours, or until it is revoked | 2 hours | 1 hour, unless the instance says |
// | A refresh token | with a token that expires | yes, used once | yes |
// | An OpenID provider | no | yes | yes |
// | A device's codes (RFC 8628) | yes | yes, from 17.2 | no |
// | A token revoked (RFC 7009) | by its API alone | yes | no |
//
// - GitHub: <https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps>.
// - GitLab: <https://docs.gitlab.com/api/oauth2/>.
// - Forgejo: <https://forgejo.org/docs/latest/user/oauth2-provider/>.
//
// So one way of asking serves all three: `Client.post`, whose secret goes in the body, and the
// `Verifier` every `Authorization` carries, whose challenge is `S256` (RFC 7636, section 4.2; RFC
// 9700, section 2.1.1). Every `Grant` asks for JSON by its `Accept`, without which GitHub answers a
// form.
//
// GitHub's OAuth is not OpenID Connect: it issues no ID token to users or apps, though it publishes a
// discovery document (<https://docs.github.com/en/apps/github-authentication-discovery-endpoints>).
// GitLab (<https://docs.gitlab.com/integration/openid_connect_provider/>) and Forgejo are OpenID
// providers, and `Instance.issuer` is what `WellKnown.OPENID_CONFIGURATION` is asked for.

import { trimmedEnd } from '@nightworksio/lunarlight-shared';

import { based } from '../address.ts';
import { Failure } from '../failure.ts';

export { TokenInfo } from './token-info.ts';

/** A forge, by the name it has in every language: the `Forge` of `@nightworksio/lunarlight-forge`. */
export type Forge = 'github' | 'gitlab' | 'forgejo';

/** What a forge is asked by: its public instance, and the paths a browser and a code go to. */
interface Asked {
    readonly at: string;
    readonly authorize: string;
    readonly exchange: string;
    /** Where a device asks for its codes, where the forge has the grant. */
    readonly device?: string;
}

/** GitHub's paths, which Forgejo has too. */
const LOGIN = { authorize: '/login/oauth/authorize', exchange: '/login/oauth/access_token' };

const FORGES: Readonly<Record<Forge, Asked>> = {
    github: { at: 'https://github.com', ...LOGIN, device: '/login/device/code' },
    gitlab: {
        at: 'https://gitlab.com',
        authorize: '/oauth/authorize',
        exchange: '/oauth/token',
        device: '/oauth/authorize_device',
    },
    forgejo: { at: 'https://codeberg.org', ...LOGIN },
};

/** A forge at a host, where a person signs in to it. */
export class Instance {
    /** The forge it is of. */
    readonly forge: Forge;
    /** Its root, with no `/` at the end. */
    readonly base: string;

    private constructor(forge: Forge, base: string) {
        this.forge = forge;
        this.base = base;
    }

    /** The public instance of `forge`: github.com, GitLab.com or Codeberg. */
    static public(forge: Forge): Instance {
        return new Instance(forge, FORGES[forge].at);
    }

    /**
     * The instance of `forge` whose web pages are below `base`, such as `https://git.example`: a
     * GitHub Enterprise Server or a GHE.com tenant, a self-managed GitLab, or a Forgejo.
     *
     * GitLab may be installed below a path of its host
     * (<https://docs.gitlab.com/install/relative_url/>), and so may Forgejo, by its `ROOT_URL`. A
     * GitHub Enterprise Server has a host of its own. The base is written as the instance names
     * itself, since that is its issuer, which its discovery document and its ID tokens are held to
     * letter for letter; a `/` at its end is left out, as each leaves it out.
     *
     * It throws `bad_url` where `base` is no `https` URL a credential may be sent below, and
     * `bad_setting` where its path is one a client would send as another, as one with `..` in it, or
     * where it has a path and the forge is GitHub.
     */
    static at(forge: Forge, base: string): Instance {
        const root = based(base, true, 'refused');
        const instance = new Instance(forge, trimmedEnd(base, '/'));
        const placed = forge !== 'github' || root.isOrigin();
        if (!placed || !root.holds(instance.tokenUrl())) {
            throw new Failure('bad_setting');
        }
        return instance;
    }

    /** Where a browser is sent to sign in (RFC 6749, section 3.1). */
    authorizeUrl(): string {
        return this.base + FORGES[this.forge].authorize;
    }

    /** Where a code is exchanged and a token refreshed (RFC 6749, section 3.2). */
    tokenUrl(): string {
        return this.base + FORGES[this.forge].exchange;
    }

    /**
     * Where a device asks for its codes (RFC 8628, section 3.1), as a `DeviceAuthorization` does,
     * whose token is then asked for at {@link Instance.tokenUrl}: GitHub's, for an app whose settings
     * enable the device flow, and GitLab's, from its 17.2 on. None for Forgejo, which has no such
     * grant.
     */
    deviceAuthorizationUrl(): string | undefined {
        const path = FORGES[this.forge].device;
        return path === undefined ? undefined : this.base + path;
    }

    /**
     * Where a token is revoked, as a `Revocation` revokes one (RFC 7009): GitLab's. None for GitHub,
     * which revokes an app's token through its REST API, and for Forgejo, where a person takes an
     * application's access back in their settings.
     */
    revocationUrl(): string | undefined {
        return this.#onGitlab('/oauth/revoke');
    }

    /** Where a token says what it is, as {@link TokenInfo} asks and reads it: GitLab's alone. */
    tokenInfoUrl(): string | undefined {
        return this.#onGitlab('/oauth/token/info');
    }

    /** The URL of `path` below its root, on GitLab alone. */
    #onGitlab(path: string): string | undefined {
        return this.forge === 'gitlab' ? this.base + path : undefined;
    }

    /**
     * The issuer its discovery document and its ID tokens name, where it is an OpenID provider: a
     * GitLab's and a Forgejo's own root. None for GitHub, which issues no ID token to whoever signs
     * a person in.
     */
    issuer(): string | undefined {
        return this.forge === 'github' ? undefined : this.base;
    }
}
