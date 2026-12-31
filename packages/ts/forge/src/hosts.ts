// The API a forge's host answers at, the forge a host is, whether an API is a server of its own
// rather than the forge's public instance, and the host of the container registry beside an API, as
// the Rust crate's `hosts` reads them.
//
// A person names a forge by the host its web pages are at, as a remote's URL or a link to an issue
// does; a client asks the forge's API. These read one into the other, as each forge places its API:
// the public instances at their own, a GHE.com tenant at `api.` before its host, and a server of its
// own below its host, at `/api/v3` (GitHub Enterprise Server), `/api/v4` (GitLab) or `/api/v1`
// (Forgejo).

import { Base } from '@nightworksio/lunarlight-http';

import { ForgeError } from './error.ts';
import { FORGES, type Forge, publicApi } from './forge.ts';

/** The host of GitHub's public instance, github.com. */
export const GITHUB_HOST = 'github.com';

/** The host of GitLab's public instance, gitlab.com. */
export const GITLAB_HOST = 'gitlab.com';

/** The host of Codeberg, the public instance of Forgejo. */
export const CODEBERG_HOST = 'codeberg.org';

/**
 * What the host of every GHE.com tenant ends with: GitHub's cloud for a company of its own,
 * `<tenant>.ghe.com`, whose API is at `api.<tenant>.ghe.com`.
 */
export const GHE_COM = '.ghe.com';

/** The host of `forge`'s public instance. */
function publicHost(forge: Forge): string {
    switch (forge) {
        case 'github':
            return GITHUB_HOST;
        case 'gitlab':
            return GITLAB_HOST;
        case 'forgejo':
            return CODEBERG_HOST;
    }
}

/** The origin of `text` as a base, where it is one `plain` allows. */
function originOf(text: string, plain: 'refused' | 'allowed'): string | undefined {
    try {
        return Base.new(text, plain).origin();
    } catch {
        // What is no base has no origin.
        return undefined;
    }
}

/**
 * `host` as origins compare it, in lower case and without the port where it is `https`'s own,
 * where it is a host alone, with any port: no scheme, path, query, fragment or login, which a URL
 * would have and a host has not.
 */
function hostAlone(host: string): string | undefined {
    if (/[/\\?#@]/u.test(host)) {
        return undefined;
    }
    return originOf(`https://${host}`, 'refused')?.slice('https://'.length);
}

/** Whether `host`, as {@link hostAlone} gives it, is a GHE.com tenant's: a name of its own before {@link GHE_COM}. */
function tenant(host: string): boolean {
    return host.endsWith(GHE_COM) && host.length > GHE_COM.length;
}

/**
 * The API `forge` answers at on the host `host`, where its web pages are: the public instance's own
 * API for its host ({@link GITHUB_HOST}, {@link GITLAB_HOST} or {@link CODEBERG_HOST}); a GHE.com
 * tenant's `https://api.<host>`; and a server of its own's `https://<host>/api/v3` on GitHub,
 * `/api/v4` on GitLab and `/api/v1` on Forgejo. The host is read in lower case, and with no port
 * where it names `https`'s own.
 *
 * @throws {ForgeError} `bad_url` where `host` is no host, with any port: a URL, a host with a path,
 *   a query, a fragment or a login, or one no client reads as a host
 */
export function apiOf(forge: Forge, host: string): string {
    const read = hostAlone(host);
    if (read === undefined) {
        throw new ForgeError('bad_url');
    }
    if (read === publicHost(forge)) {
        return publicApi(forge);
    }
    switch (forge) {
        case 'github':
            return tenant(read) ? `https://api.${read}` : `https://${read}/api/v3`;
        case 'gitlab':
            return `https://${read}/api/v4`;
        case 'forgejo':
            return `https://${read}/api/v1`;
    }
}

/**
 * The API `forge` answers at for the instance whose web pages are below `root`, written as an
 * instance a sign-in is asked at: `https://git.example`, or `https://example.com/gitlab` for a
 * GitLab or a Forgejo installed below a path of its host. A root that is an origin alone is read as
 * its host is by {@link apiOf}; one with a path keeps it as it is written, but for a `/` at its end,
 * and its API is below it, at `/api/v4` on GitLab and `/api/v1` on Forgejo. So every URL of that
 * API keeps the path.
 *
 * @throws {ForgeError} `bad_url` where `root` is no `https` URL a token may be sent below: any
 *   other scheme, a login, a query or a fragment; where its path is one a client would send as
 *   another, as one with `..` in it; and where it has a path and the forge is GitHub, whose servers
 *   each have a host of their own
 */
export function apiAt(forge: Forge, root: string): string {
    let read: Base;
    try {
        read = Base.new(root, 'refused');
    } catch {
        throw new ForgeError('bad_url');
    }
    if (read.isOrigin()) {
        // A base read with plain HTTP refused is `https`, so its host follows the scheme.
        return apiOf(forge, read.origin().slice('https://'.length));
    }
    if (forge === 'github') {
        throw new ForgeError('bad_url');
    }
    const below = forge === 'gitlab' ? '/api/v4' : '/api/v1';
    const api = `${withoutTrailingSlashes(read.toString())}${below}`;
    if (!read.holds(api)) {
        throw new ForgeError('bad_url');
    }
    return api;
}

/**
 * The forge whose web pages are at `host`, where it is known by its host alone: a public
 * instance's, and GitHub for a GHE.com tenant's. Nothing for any other host, whose forge only its
 * owner can say, nor for what is no host.
 */
export function forgeOf(host: string): Forge | undefined {
    const read = hostAlone(host);
    if (read === undefined) {
        return undefined;
    }
    return tenant(read) ? 'github' : FORGES.find((forge) => publicHost(forge) === read);
}

/**
 * Where the host of an API stands among its forge's: the forge's public instance, or any other by
 * the host of its web pages, with any port, a `tenant` of GHE.com, which GitHub runs, or a server
 * run by whoever runs it.
 */
type Placed = 'public' | { readonly host: string; readonly tenant: boolean };

/** Where the API of `forge` at `api` stands, by its origin; nothing where it is no API's URL. */
function placed(forge: Forge, api: string): Placed | undefined {
    const origin = originOf(api, 'allowed');
    if (origin === undefined) {
        return undefined;
    }
    if (origin === originOf(publicApi(forge), 'refused')) {
        return 'public';
    }
    const host = origin.slice(origin.indexOf('://') + 3);
    const web = host.slice('api.'.length);
    return forge === 'github' && host.startsWith('api.') && tenant(web)
        ? { host: web, tenant: true }
        : { host, tenant: false };
}

/**
 * Whether the API at `api` is a server of `forge`'s own, run by whoever runs it, rather than the
 * forge's public instance or, on GitHub, a GHE.com tenant, which GitHub runs: what a caller tells
 * apart where a server may lag the public instance, as GitHub Enterprise Server does. It is told by
 * the API's origin, so a path, a `/` at its end or a case of its host does not change it; what is
 * no API's URL is no server.
 */
export function isServer(forge: Forge, api: string): boolean {
    const at = placed(forge, api);
    return typeof at === 'object' && !at.tenant;
}

/**
 * The host of the container registry beside `forge`'s API at `api`, with any port, as an image's
 * name begins with it: `ghcr.io` for github.com, `containers.<host>` for a GHE.com tenant and for a
 * GitHub Enterprise Server, which has one where its administrator turned on subdomain isolation;
 * `registry.gitlab.com` for GitLab.com; and on Forgejo the instance's own host. Nothing for a
 * self-managed GitLab, whose administrator chooses the host and the port and whose API names them
 * with each image, and for what is no API's URL.
 */
export function containerRegistryOf(forge: Forge, api: string): string | undefined {
    const at = placed(forge, api);
    if (at === undefined) {
        return undefined;
    }
    const host = at === 'public' ? undefined : at.host;
    switch (forge) {
        case 'github':
            return host === undefined ? 'ghcr.io' : `containers.${host}`;
        case 'gitlab':
            return host === undefined ? 'registry.gitlab.com' : undefined;
        case 'forgejo':
            return host ?? CODEBERG_HOST;
    }
}

/**
 * The URL without the slashes it ends in, cut by hand so no pattern reads the run of them again.
 * Before its first character there is none, so a URL of slashes alone ends at its start.
 */
function withoutTrailingSlashes(url: string): string {
    let end = url.length;
    while (url[end - 1] === '/') {
        end -= 1;
    }
    return url.slice(0, end);
}
