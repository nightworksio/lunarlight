import type { SecretText } from '../../secret/src/index.ts';
import { SetCookie } from './cookie.ts';
import { type Link, type WrittenLink } from './link.ts';
import { type MediaReading, MediaType } from './media.ts';
import { type Headers } from './retry.ts';
/**
 * What a request came to, as the caller's client received it: the status, the headers in the
 * order they arrived, and the body, as bytes or text, or `null` where it was longer than the
 * client reads. Nothing here sends a request, so a package that asks a service hands the caller a
 * request and takes this back.
 */
export interface HttpResponse {
    readonly status: number;
    readonly headers: Headers;
    readonly body: Uint8Array | string | null;
    /**
     * The most bytes of the body the client read, which a body of `null` was longer than: the
     * request's `mostBytes` as the client that sent it read it, which may be less than the request
     * asked for where what sent it on reads less. A client that names it has a body too long named
     * by the limit that held, as the Rust crate's `Response::most` names it.
     */
    readonly mostBytes?: number;
}
/**
 * What a message says of the limit a body too long was read within, after its own sentence: `,
 * which is 1 byte`, `, which is 4096 bytes`, or nothing where the response names no limit. Every
 * package's error for an answer too long words it so, as the Rust crate's `TooLong::clause` does.
 */
export declare function tooLongClause(mostBytes: number | undefined): string;
/** Whether the status of `response` is a success, `2xx`. */
export declare function succeeded(response: HttpResponse): boolean;
/**
 * The length the body of `response` is announced as, by its `Content-Length`, for a client that
 * reads a stream: a body announced as longer than the request reads is not read at all, so the
 * answer is a response with no body even where the body then breaks off or stalls.
 *
 * Nothing is announced by a status that carries no content (`1xx`, `204` and `304`, whose length
 * is that of a body not sent), nor where a `Content-Encoding` is named, as a client that decodes the
 * body, as `fetch` does, reads another length than the one announced, nor where a
 * `Transfer-Encoding` is named, which RFC 9112 §6.3 puts above any length. The fields may repeat the
 * one length, in one list or several (RFC 9110 §8.6); a value that is not decimal digits, a length
 * past what 64 bits hold, or two lengths that differ announce nothing. Whatever is announced is the
 * sender's word alone, so the body is measured as it is read all the same. The answer to a `HEAD`
 * names the length of a body it does not send, which a client tells before it asks this.
 */
export declare function announcedLengthOf(response: HttpResponse): bigint | undefined;
/** The first value of the header `name` of `response`, in any case of ASCII, where it was sent. */
export declare function headerOf(response: HttpResponse, name: string): string | undefined;
/**
 * The cookies `response` sets, one for each `Set-Cookie` that reads as one, in the order they were
 * sent, as {@link SetCookie.parse} reads them.
 */
export declare function cookiesSetBy(response: HttpResponse): SetCookie[];
/**
 * What the body of `response` is, as its `Content-Type` read as `reading` says it is: nothing where
 * it says nothing, or nothing that can be read as a media type.
 */
export declare function mediaTypeOf(response: HttpResponse, reading?: MediaReading): MediaType | undefined;
/**
 * How long the `Retry-After` of `response` asks to wait, in nanoseconds, as {@link retryAfter}
 * reads it.
 */
export declare function retryAfterOf(response: HttpResponse): bigint | undefined;
/**
 * Whether `response` refuses the request for the service's rate limit: a `429`, or a `403` that
 * asks to be retried after a while or says that no request is left.
 *
 * Several services answer a rate limit reached with `403`, the status they also refuse a
 * credential with, and the two call for opposite things: a wait cures the one and never the other.
 * A `403` that says nothing of a wait or of the requests left refuses the credential. A service
 * that says it in its body as well, as GitHub's message does, is read by the caller, who knows the
 * service. The requests left are `RateLimit-Remaining`, or else `X-RateLimit-Remaining`, where it
 * is a count.
 */
export declare function rateLimited(response: HttpResponse): boolean;
/**
 * How many more requests the service's rate limit lets through before it resets, as the
 * `RateLimit-Remaining` of `response` or else its `X-RateLimit-Remaining` counts them. None left
 * on a refusal is what tells a refusal for the rate limit from one for the credential, where a
 * service answers both with `403`. Nothing where neither is sent or neither is a count.
 */
export declare function rateLimitRemainingOf(response: HttpResponse): bigint | undefined;
/**
 * How long to wait before asking again, in nanoseconds, where a rate limit refuses the request: the
 * `Retry-After` of `response`, or else how long until the limit resets. Nothing where it says
 * neither.
 *
 * The reset is the first of `RateLimit-Reset`, `X-RateLimit-Reset-After` and `X-RateLimit-Reset`
 * that can be read: the seconds to wait, or the moment the limit resets, as seconds since 1970, an
 * RFC 3339 timestamp or an HTTP date, measured from the response's `Date`. A count of seconds of a
 * billion or more is a moment, and a smaller one a wait: no service asks for a wait of 31 years,
 * and no reset is due before 2001.
 *
 * The wait is asked for whatever the status: a caller reads it where {@link rateLimited} says the
 * answer is a refusal for the limit, or where it knows another way that it is.
 */
export declare function rateLimitWait(response: HttpResponse): bigint | undefined;
/**
 * Every link `response` points onward with, in its `Link` fields (RFC 8288), in the order they were
 * written: the fields read as one list, so the bytes and the links are counted across all of them.
 * None where there is no `Link`. Nothing is read of a field that is not whole: a list missing links
 * reads as a shorter list.
 *
 * @throws {LinkError} where the fields together are longer or hold more links than are read, or
 *   are not written as RFC 8288 says
 */
export declare function linksOf(response: HttpResponse): Link[];
/**
 * Every link of the `Link` fields of `response` that can be read, in the order they were written,
 * each link that cannot passed over as {@link Link.parseLenient} passes it over: for a service that
 * writes one link no reader takes beside those a caller wants.
 *
 * @throws {LinkError} where the fields together are longer or hold more links that can be read than
 *   are read: the bounds are the same as for {@link linksOf}
 */
export declare function linksLenientOf(response: HttpResponse): Link[];
/**
 * Why the next page a response names is not followed: it is at another origin than the page that
 * names it, the one it is at where it has one. An origin holds no credential, so it is shown; a page
 * that is no URL a reference is resolved against leads to none, and a next page with a login in it
 * is at none.
 */
export declare class NextPageError extends Error {
    readonly name = "NextPageError";
    /** The fault's name, the same in every language. */
    readonly kind = "elsewhere";
    /** The origin the next page is at, where it has one. */
    readonly origin: string | undefined;
    /** @internal */
    constructor(origin: string | undefined);
}
/**
 * The next page of the listing `response` is a page of, as the Rust crate reads it: the target of
 * the link its `Link` fields name `next`, resolved against `page`, the URL that was asked for, and
 * held to `page`'s origin. Nothing where no link is `next`, which ends the listing.
 *
 * The links are read strictly, as {@link linksOf} reads them: a field that cannot be read is
 * refused, where passing a link over could pass over the `next` one and end a listing early,
 * unsaid. The target is resolved as RFC 3986 §5.2 resolves a reference, with nothing normalised,
 * as {@link resolve} does, so every language follows the same URL; a client that sends it reads a
 * `%2e%2e` in its path as `..`, so a caller that holds its pages below a path holds the path it
 * sends, as a base's `holds` does. A next page with a login in its authority is at no origin: a
 * client sends the login on as a credential of its own, beside the one the listing carries, and
 * one client refuses such a URL where another sends it. The URL is given as {@link led} gives one,
 * its origin shown and the rest held as a secret, since a service signs the links it pages with.
 *
 * @throws {LinkError} where the `Link` fields cannot be read, as {@link linksOf} refuses them
 * @throws {NextPageError} where the next page is at another origin than `page`, or at none, or
 *   `page` is no URL that a reference is resolved against
 */
export declare function nextPageOf(response: HttpResponse, page: string): SecretText | undefined;
/**
 * Why the target of a `next` link read as written is not followed: it is no URI reference, holding
 * white space, a control character or a `<`, which a strict reading refuses a link for; or it
 * resolves to another origin than the page that names it, the one it is at where it has one, as a
 * {@link NextPageError} says. An origin holds no credential, so it is given. It is no `Error`, and
 * carries no message: a caller that reads links as written words its own refusal, and `kind` names
 * the reason alike in every language.
 */
export type Untaken = {
    readonly kind: 'unreadable';
} | {
    readonly kind: 'elsewhere';
    readonly origin: string | undefined;
};
/**
 * The next page a response names, as {@link nextPageAsWrittenOf} reads it: its URL, resolved
 * against the page and at its origin, given as {@link led} gives one; or a `next` link whose target
 * is not followed, as it was written, and why, for the caller to refuse in its own words.
 */
export type NextPage = {
    readonly next: 'at';
    readonly url: SecretText;
} | {
    readonly next: 'untaken';
    readonly link: WrittenLink;
    readonly why: Untaken;
};
/**
 * The next page of the listing `response` is a page of, its links read as written, as
 * {@link linksAsWrittenOf} reads them, as the Rust crate reads it: for a caller that judges a
 * target itself, where a service writes a link no strict reading takes beside the one it wants.
 * Nothing where no link is `next`, which ends the listing.
 *
 * A part of a field that is no link is passed over, rather than the field refused, and the first
 * link that is `next` is the one followed, as {@link nextPageOf} follows it: resolved against
 * `page` and held to its origin, a login at none, the URL given as that gives one. A target it
 * cannot take is handed back as `untaken`, with the link as written and why, for the caller to
 * refuse in its own words: one that is no URI reference, holding white space, a control character
 * or a `<`, which no client sends as it is, and one at another origin than `page`, or at none.
 *
 * @throws {LinkError} where the fields together are longer or hold more links that can be read than
 *   are read: the bounds are the same as for {@link linksOf}
 */
export declare function nextPageAsWrittenOf(response: HttpResponse, page: string): NextPage | undefined;
/**
 * Every link of the `Link` fields of `response` as it is written, its target unchecked, in the
 * order they were written, as {@link Link.parseAsWritten} reads them: for a caller that judges each
 * target itself, so that one no strict reading takes reaches it.
 *
 * @throws {LinkError} where the fields together are longer or hold more links that can be read than
 *   are read: the bounds are the same as for {@link linksOf}
 */
export declare function linksAsWrittenOf(response: HttpResponse): WrittenLink[];
