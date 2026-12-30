// The check that a request which changes something was sent by the application's own pages, and
// not by another site's in the person's browser.

import { utf8 } from '@nightworksio/lunarlight-shared';
import { originOf } from '@nightworksio/lunarlight-http';
import {
    REDACTED,
    Secret,
    SecretText,
    type SecretTextLike,
    inspectedAs,
} from '@nightworksio/lunarlight-secret';

import { SessionError } from './error.ts';
import { checked, handed } from './wasm.ts';

/** The methods that change nothing, and are let through whoever sent them. */
export const SAFE_METHODS: readonly string[] = ['GET', 'HEAD', 'OPTIONS', 'TRACE'];

/**
 * What a request carries of a header that is sent once: `undefined` or `null` where it carries
 * none, its text where it carries one, and every value, in order, where it may carry more, as the
 * platform's `Headers` cannot tell.
 */
export type Carried = string | readonly string[] | null | undefined;

/** Where a request was sent from, as the browser says. */
export type Sent = 'own' | 'elsewhere' | 'unsaid';

/** A header's value as a browser writes it: visible ASCII and tabs alone. */
const WRITTEN = /^[\t\x20-\x7e]*$/;

/** What a request carries of a header, read: none, its one text, or what no browser sent. */
function read(carried: Carried): { readonly absent: boolean; readonly text?: string } {
    if (carried === undefined || carried === null) {
        return { absent: true };
    }
    const values = typeof carried === 'string' ? [carried] : carried;
    if (values.length === 0) {
        return { absent: true };
    }
    const [one] = values;
    return values.length === 1 && one !== undefined && WRITTEN.test(one)
        ? { absent: false, text: one }
        : { absent: false };
}

/**
 * The synchronizer token of the session a request carries, and the one the request carried back, in
 * its form's field or its script's header.
 *
 * What was carried back is the token itself where it holds, so it is held as a secret from here:
 * printing, inspecting and encoding a form write the redaction of each, and whether the request
 * carried one.
 */
export class Form {
    readonly #expected: Secret;
    readonly #presented: Secret | undefined;

    /**
     * The session's token `expected`, and the one the request carried, where it carried one: plain
     * text as it was read, or a secret, which is taken as it is.
     */
    constructor(expected: Secret, presented?: SecretTextLike | null) {
        this.#expected = expected;
        this.#presented =
            presented === undefined || presented === null
                ? undefined
                : new Secret(SecretText.of(presented).expose());
    }

    /**
     * Whether the request carried back its session's token, compared whatever the first difference.
     * An empty token is none: a session kept without one, or with one read back as nothing, is held
     * by no request, rather than by every request that carries an empty field.
     */
    holds(): boolean {
        const presented = this.#presented;
        return (
            this.#expected.expose() !== '' &&
            presented !== undefined &&
            this.#expected.matches(utf8(presented.expose()))
        );
    }

    /** Each token, the one carried back where there is one, to hand the module. @internal */
    tokens(): readonly [expected: string, presented: string | undefined] {
        return [this.#expected.expose(), this.#presented?.expose()];
    }

    /** The redaction of each token, and `null` where the request carried none. */
    toJSON(): { expected: string; presented: string | null } {
        return {
            expected: this.#expected.redacted(),
            presented: this.#presented === undefined ? null : REDACTED,
        };
    }
}

// Node's inspector shows a form as the crate's `Debug` does: the redaction of each token.
inspectedAs(Form, 'Form', (form) => form.toJSON());

/** The check against requests sent by another site: the origins the application's pages are served from. */
export class CrossSite {
    readonly #origins: readonly string[];

    private constructor(origins: readonly string[]) {
        this.#origins = origins;
    }

    /**
     * The check for an application whose pages are served from `origins`, each such as
     * `https://notes.example`: a request whose `Origin` is one of them is its own. Refused as
     * `bad_origin` where one is no URL of `https` or `http` with a host.
     */
    static of(origins: Iterable<string>): CrossSite {
        const read = [...origins].map(
            (origin) => originOf(origin) ?? thrown(new SessionError('bad_origin')),
        );
        return new CrossSite(read);
    }

    /** The origins it takes as the application's own, each as an `Origin` names one. */
    origins(): readonly string[] {
        return this.#origins;
    }

    /**
     * Where a request of `method` that carries `site` of `Sec-Fetch-Site` and `origin` of `Origin`
     * was sent from, as the browser says: a safe method, compared as written, changes nothing and is
     * `own`; a `Sec-Fetch-Site` of `same-origin` or `none` is `own`; an `Origin` is `own` where it is
     * one of the application's and `elsewhere` where it is not, `null`, twice or not text among
     * them; a `Sec-Fetch-Site` with no `Origin` is `elsewhere`; and a request that says neither is
     * `unsaid`.
     */
    sent(method: string, site: Carried, origin: Carried): Sent {
        if (SAFE_METHODS.includes(method)) {
            return 'own';
        }
        const fetched = read(site);
        if (fetched.text === 'same-origin' || fetched.text === 'none') {
            return 'own';
        }
        const from = read(origin);
        if (from.text !== undefined && this.#trusts(from.text)) {
            return 'own';
        }
        if (!from.absent || !fetched.absent) {
            return 'elsewhere';
        }
        return 'unsaid';
    }

    /**
     * Whether a request of `method` that carries `site` and `origin` may change something: where it
     * is the application's own, and where it says neither, where it carries no session, so `form` is
     * none, or carries back its session's token. Refused as `cross_origin` where the browser says
     * another site sent it, and as `form_token` where it says nothing, carries a session, and does
     * not carry back its token.
     */
    check(method: string, site: Carried, origin: Carried, form?: Form): Sent {
        const asked = handed();
        if (asked !== undefined) {
            return checked(asked, this.#origins, method, site, origin, form?.tokens());
        }
        const sent = this.sent(method, site, origin);
        if (sent === 'elsewhere') {
            throw new SessionError('cross_origin');
        }
        if (sent === 'unsaid' && form !== undefined && !form.holds()) {
            throw new SessionError('form_token');
        }
        return sent;
    }

    /** Whether `origin`, as a browser's `Origin` writes it, is one of the application's. */
    #trusts(origin: string): boolean {
        const read = originOf(origin);
        return read !== undefined && this.#origins.includes(read);
    }
}

function thrown(error: Error): never {
    throw error;
}
