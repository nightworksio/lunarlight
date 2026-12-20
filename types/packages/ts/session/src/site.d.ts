import { Secret, type SecretTextLike } from '../../secret/src/index.ts';
/** The methods that change nothing, and are let through whoever sent them. */
export declare const SAFE_METHODS: readonly string[];
/**
 * What a request carries of a header that is sent once: `undefined` or `null` where it carries
 * none, its text where it carries one, and every value, in order, where it may carry more, as the
 * platform's `Headers` cannot tell.
 */
export type Carried = string | readonly string[] | null | undefined;
/** Where a request was sent from, as the browser says. */
export type Sent = 'own' | 'elsewhere' | 'unsaid';
/**
 * The synchronizer token of the session a request carries, and the one the request carried back, in
 * its form's field or its script's header.
 *
 * What was carried back is the token itself where it holds, so it is held as a secret from here:
 * printing, inspecting and encoding a form write the redaction of each, and whether the request
 * carried one.
 */
export declare class Form {
    #private;
    /**
     * The session's token `expected`, and the one the request carried, where it carried one: plain
     * text as it was read, or a secret, which is taken as it is.
     */
    constructor(expected: Secret, presented?: SecretTextLike | null);
    /**
     * Whether the request carried back its session's token, compared whatever the first difference.
     * An empty token is none: a session kept without one, or with one read back as nothing, is held
     * by no request, rather than by every request that carries an empty field.
     */
    holds(): boolean;
    /** Each token, the one carried back where there is one, to hand the module. @internal */
    tokens(): readonly [expected: string, presented: string | undefined];
    /** The redaction of each token, and `null` where the request carried none. */
    toJSON(): {
        expected: string;
        presented: string | null;
    };
}
/** The check against requests sent by another site: the origins the application's pages are served from. */
export declare class CrossSite {
    #private;
    private constructor();
    /**
     * The check for an application whose pages are served from `origins`, each such as
     * `https://notes.example`: a request whose `Origin` is one of them is its own. Refused as
     * `bad_origin` where one is no URL of `https` or `http` with a host.
     */
    static of(origins: Iterable<string>): CrossSite;
    /** The origins it takes as the application's own, each as an `Origin` names one. */
    origins(): readonly string[];
    /**
     * Where a request of `method` that carries `site` of `Sec-Fetch-Site` and `origin` of `Origin`
     * was sent from, as the browser says: a safe method, compared as written, changes nothing and is
     * `own`; a `Sec-Fetch-Site` of `same-origin` or `none` is `own`; an `Origin` is `own` where it is
     * one of the application's and `elsewhere` where it is not, `null`, twice or not text among
     * them; a `Sec-Fetch-Site` with no `Origin` is `elsewhere`; and a request that says neither is
     * `unsaid`.
     */
    sent(method: string, site: Carried, origin: Carried): Sent;
    /**
     * Whether a request of `method` that carries `site` and `origin` may change something: where it
     * is the application's own, and where it says neither, where it carries no session, so `form` is
     * none, or carries back its session's token. Refused as `cross_origin` where the browser says
     * another site sent it, and as `form_token` where it says nothing, carries a session, and does
     * not carry back its token.
     */
    check(method: string, site: Carried, origin: Carried, form?: Form): Sent;
}
