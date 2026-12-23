// A request held to the hosts its secrets are bound to, as the Rust crate's `Request` holds one.
//
// A secret bound to hosts, as the `secret` package binds one, is held to them here. The URL and
// each header value hold their secrets as secrets, binding and all; a body that is a secret holds
// its own; and a body sealed from a text keeps the name and the hosts of each bound secret written
// into it. `misdirected` says which of them the request would take where it may not go, and no
// client sends a request it answers for, as `unsendable` says.

import {
    type Carried,
    type Misdirected,
    Secret,
    type SecretText,
} from '@nightworksio/lunarlight-secret';

import { agreed } from './base.ts';
import type { HttpRequest } from './flow.ts';

/**
 * `request` with `body` written out as its body, sealed, as the Rust crate's `Request::sealed_from`
 * seals one: held as a secret, so shown by no value, and held to the hosts of every bound secret
 * in `body`, which the request keeps by name and hosts beside it, as its `carries`.
 *
 * It is how a secret reaches a body: a form's field or a JSON string's value is written into the
 * text as the secret it is, and the value is exposed here and nowhere before.
 */
export function sealedFrom(request: HttpRequest, body: SecretText): HttpRequest {
    return { ...request, body: Secret.of(body.expose()), carries: body.carried() };
}

/**
 * The bound secret `request` would take where it may not go, and the host, or nothing where every
 * secret it carries may go to its URL: what {@link misdirectedTo} answers for the request's own
 * URL.
 */
export function misdirected(request: HttpRequest): Misdirected | undefined {
    return misdirectedTo(request, request.url);
}

/**
 * The first bound secret `request` carries that may not be sent to `url`, and the host, or nothing
 * where each may: the secrets of its own URL, then of its headers in order, then of its body.
 *
 * It is the one place a request is held to what its secrets are bound to. A client asks it of the
 * request's own URL before it sends, and whatever follows a redirect asks it of the URL the
 * redirect leads to before it follows, so the two cannot answer differently.
 *
 * The host is the one every reader of `url` finds, as an origin's is (`originOf`), held to
 * the grammar the hosts a secret is bound to are written in. A URL that is not `http` or `https`,
 * or whose host a client could read as another, or is not written as a name or an address is,
 * takes no bound secret. The port is the URL's own and is not asked: a secret is bound to hosts.
 */
export function misdirectedTo(request: HttpRequest, url: SecretText): Misdirected | undefined {
    const place = agreed(url.expose());
    const host = place?.[1];
    const secure = place?.[0] === 'https';
    return carriedBy(request)
        .map((carried) => carried.misdirected(host, secure))
        .find((refused) => refused !== undefined);
}

/**
 * The bound secrets `request` carries, each by its name and its hosts: those of its URL, then of
 * its headers in order, then of a body that is a secret, then those it keeps beside its body.
 */
function carriedBy(request: HttpRequest): Carried[] {
    const { url, headers, body, carries = [] } = request;
    const sealed = body instanceof Secret ? body.carried() : undefined;
    return [
        ...url.carried(),
        ...headers.flatMap(([, value]) => value.carried()),
        ...(sealed === undefined ? [] : [sealed]),
        ...carries,
    ];
}
