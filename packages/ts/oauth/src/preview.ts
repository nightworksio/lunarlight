// A request as it would be written, with every credential left empty, for a caller that shows
// what it would send.

import { type HttpRequest, exposedBody } from '@nightworksio/lunarlight-http';

/**
 * A request as {@link Grant.request}, {@link DeviceAuthorization.request} or
 * {@link Revocation.request} writes it, with every credential it carries left empty: for a caller
 * that shows what it would send, as a dry run does, holding no credential or not showing one.
 *
 * Each credential is written as an empty value in its place: a refresh token, an assertion, a code
 * and its verifier, a device code, a token exchanged or revoked, a client's secret or assertion in
 * the body, and its secret in HTTP Basic, which carries the client's id and an empty password.
 * Everything else is as the request writes it, header by header and the body byte for byte.
 *
 * It is no `HttpRequest`: its URL, its headers' values and its body are plain text, and it has no
 * bound to read an answer within, so no client takes it. A request with a credential left empty is
 * refused where it is written. It holds no credential, so it is shown as it is.
 */
export interface Preview {
    /** Its method: `POST`, as every request's here. */
    readonly method: string;
    /** The endpoint it is for. */
    readonly url: string;
    /** Its headers, each name with its value, in the order the request writes them. */
    readonly headers: readonly (readonly [string, string])[];
    /** Its body, the form. */
    readonly body: string;
}

/** What `request` writes, which carries no credential that is not empty. */
export function previewOf(request: HttpRequest): Preview {
    return Object.freeze({
        method: request.method,
        url: request.url.expose(),
        headers: Object.freeze(
            request.headers.map(([name, value]) => Object.freeze([name, value.expose()] as const)),
        ),
        // A request's body is its form, a text.
        body: String(exposedBody(request)),
    });
}
