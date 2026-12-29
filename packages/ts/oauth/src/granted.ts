// What an access token says, once what checked it took it: who it is of, what it may do, and until
// when.

import { wholeSecond } from '@nightworksio/lunarlight-clock';
import { LATEST_TIMESTAMP } from '@nightworksio/lunarlight-http';
import { type Json, JsonNumber, JsonObject } from '@nightworksio/lunarlight-json';
import { inspectedAs, redaction } from '@nightworksio/lunarlight-secret';

import { count, strings, text } from './answer.ts';
import { Failure } from './failure.ts';
import { Refused } from './refused.ts';
import type { TokenForm } from './token-form.ts';

/** What a token says, member by member. */
interface Says {
    readonly issuer: string | undefined;
    readonly audiences: readonly string[];
    readonly subject: string | undefined;
    readonly clientId: string | undefined;
    readonly id: string | undefined;
    readonly issued: Date | undefined;
    readonly begins: Date | undefined;
    readonly expires: Date | undefined;
    readonly scopes: readonly string[];
    readonly roles: readonly string[];
    readonly groups: readonly string[];
    readonly entitlements: readonly string[];
    readonly claims: ReadonlyMap<string, Json>;
}

/**
 * An access token that was checked, and what it says.
 *
 * {@link AccessTokens} answers one for a JWT (RFC 9068), and {@link Introspector} one for a token its
 * issuer was asked about (RFC 7662), so an API reads either the same way. A JWT always says who
 * issued it, whom it is about, the client it was given to, its id and its times; an introspected one
 * says what its issuer answered. Where the issuer's {@link TokenForm} has a claim in another place than
 * RFC 9068 does, it is read there.
 *
 * It does not hold the token. What it says is often personal, so its JSON and what Node's inspector
 * prints show who issued it, for whom, the client and the scopes, and neither whom it is about nor
 * any other claim.
 */
export class AccessToken {
    /** Who issued it, its `iss`, where it says. */
    readonly issuer: string | undefined;
    /** Whom it is for, its `aud`: every audience it names, this API's own among them where one was asked for. */
    readonly audiences: readonly string[];
    /**
     * Whom it is about, its `sub`: a person, unique within its issuer, or the client itself where no
     * person took part (RFC 9068, section 2.2).
     */
    readonly subject: string | undefined;
    /** The client it was given to, its `client_id`, or what stands for it in the issuer's {@link TokenForm}. */
    readonly clientId: string | undefined;
    /**
     * Its own id, its `jti`, for a record of what was done with it, or what stands for it in the
     * issuer's {@link TokenForm}, and nothing where a token of that form has none.
     */
    readonly id: string | undefined;
    /** When it was issued, its `iat`. */
    readonly issued: Date | undefined;
    /** When it expires, its `exp`, without the leeway it was checked with. */
    readonly expires: Date | undefined;
    /**
     * The scopes it was granted, its `scope` cut at each space, or what stands for it in the issuer's
     * {@link TokenForm}.
     */
    readonly scopes: readonly string[];
    /**
     * The roles of whom it is about, its `roles` (RFC 9068, section 2.2.3.1): each a text, or the
     * `value` of an item written as RFC 7643 writes one.
     */
    readonly roles: readonly string[];
    /** The groups whom it is about is in, its `groups`, read as the roles are. */
    readonly groups: readonly string[];
    /** What whom it is about is entitled to, its `entitlements`, read as the roles are. */
    readonly entitlements: readonly string[];
    readonly #begins: Date | undefined;
    readonly #claims: ReadonlyMap<string, Json>;

    private constructor(says: Says) {
        this.issuer = says.issuer;
        this.audiences = says.audiences;
        this.subject = says.subject;
        this.clientId = says.clientId;
        this.id = says.id;
        this.issued = says.issued;
        this.expires = says.expires;
        this.scopes = says.scopes;
        this.roles = says.roles;
        this.groups = says.groups;
        this.entitlements = says.entitlements;
        this.#begins = says.begins;
        this.#claims = says.claims;
    }

    /**
     * What `root`, a token's claims or an introspection's answer, says, each thing where `form` has it:
     * `malformed` where a member read here is not of its type. The two name what they share alike (RFC
     * 7662, section 2.2).
     *
     * @internal
     */
    static read(root: JsonObject, form: TokenForm): AccessToken {
        return new AccessToken({
            issuer: text(root, 'iss'),
            audiences: audiences(root),
            subject: text(root, 'sub'),
            clientId: text(root, form.client),
            id: form.id === undefined ? undefined : text(root, form.id),
            issued: instant(root, 'iat'),
            begins: instant(root, 'nbf'),
            expires: instant(root, 'exp'),
            scopes: scopes(root, form),
            roles: roles(root, form.roles),
            groups: rights(root, 'groups'),
            entitlements: rights(root, 'entitlements'),
            claims: new Map(root.members()),
        });
    }

    /**
     * Whether it says all a JWT access token has to: its issuer, its subject, its client and its id,
     * none of them empty, and when it was issued and expires (RFC 9068, section 2.2); and its id only
     * where `form` has one.
     *
     * @internal
     */
    isWhole(form: TokenForm): boolean {
        return (
            [this.issuer, this.subject, this.clientId].every(Boolean) &&
            (form.id === undefined || Boolean(this.id)) &&
            this.issued !== undefined &&
            this.expires !== undefined
        );
    }

    /**
     * Whether it is meant for one of `ours`.
     *
     * @internal
     */
    isFor(ours: readonly string[]): boolean {
        return this.audiences.some((audience) => ours.includes(audience));
    }

    /**
     * That it holds at `now`, in milliseconds since 1970, with `leeway` seconds either side for a
     * clock that is off, each time asked in whole seconds: `expired` from its expiry on, and
     * `not_yet_valid` before it begins or was issued.
     *
     * @internal
     */
    timely(now: number, leeway: number): void {
        const second = wholeSecond(now);
        if (this.expires !== undefined && second >= secondOf(this.expires) + leeway) {
            throw new Refused('expired');
        }
        const latest = second + leeway;
        if (
            [this.#begins, this.issued].some(
                (from) => from !== undefined && secondOf(from) > latest,
            )
        ) {
            throw new Refused('not_yet_valid');
        }
    }

    /**
     * Its claim `name` where that is a text, such as `acr` or one the issuer defines, and none where
     * it is anything else.
     */
    claim(name: string): string | undefined {
        const said = this.#claims.get(name);
        return typeof said === 'string' ? said : undefined;
    }

    /**
     * That it was granted every one of `scopes`: what a route asks of the token it is called with. It
     * throws a {@link Refused} of `insufficient_scope` where it lacks one.
     */
    granted(scopes: readonly string[]): void {
        if (!scopes.every((scope) => this.scopes.includes(scope))) {
            throw new Refused('insufficient_scope');
        }
    }

    /** Whose it is and what it may do, and nothing of a person. */
    toJSON(): object {
        return {
            issuer: this.issuer ?? null,
            audiences: this.audiences,
            clientId: this.clientId ?? null,
            scopes: this.scopes,
            expires: this.expires ?? null,
            subject: redaction(undefined),
        };
    }
}

inspectedAs(AccessToken, 'AccessToken', (one) => one.toJSON());

/**
 * That `root` binds the token to no key: a token with a `cnf` is good only with the proof of a key
 * (RFC 7800, section 3.1), which a bearer does not give, and nothing here checks one. It is `bound`
 * where it has one, whatever it holds.
 */
export function unbound(root: JsonObject): void {
    if (root.member('cnf') !== undefined) {
        throw new Refused('bound');
    }
}

/** The whole second `at` is, a time read by {@link instant}. */
function secondOf(at: Date): number {
    return at.getTime() / 1000;
}

/** The `aud` of `root`: one text, or a list of them (RFC 7519, section 4.1.3), and none where it has none. */
function audiences(root: JsonObject): readonly string[] {
    const said = root.member('aud');
    return typeof said === 'string' ? [said] : (strings(root, 'aud') ?? []);
}

/**
 * The time the member `name` of `root` says, where it has one: a number of seconds since 1970 (RFC
 * 7519, section 2), whose fraction is passed over. It is `malformed` where it is no such number: a
 * text, one below zero or written with an exponent, or one past the last second a time may be.
 */
export function instant(root: JsonObject, name: string): Date | undefined {
    const said = root.member(name);
    if (said === undefined) {
        return undefined;
    }
    const whole =
        said instanceof JsonNumber ? /^(\d+)(?:\.\d+)?$/.exec(said.written)?.[1] : undefined;
    const second = whole === undefined ? undefined : count(whole);
    if (second === undefined || second > LATEST_TIMESTAMP) {
        throw new Failure('malformed');
    }
    return new Date(second * 1000);
}

/**
 * The scopes `root` grants, where `form` has them: one text cut at each space (RFC 6749, section 3.3),
 * or a list with a text for each. It is `malformed` where they are not written as `form` says.
 */
function scopes(root: JsonObject, form: TokenForm): readonly string[] {
    return form.listed
        ? (strings(root, form.scopes) ?? [])
        : (text(root, form.scopes) ?? '').split(' ').filter((scope) => scope !== '');
}

/**
 * The roles in the list `path` leads to from `root`, read as {@link rights} reads one, and none where
 * it leads to nothing.
 */
function roles(root: JsonObject, path: readonly string[]): readonly string[] {
    const last = path.at(-1);
    let at: Json | undefined = root;
    for (const name of path.slice(0, -1)) {
        at = at instanceof JsonObject ? at.member(name) : undefined;
    }
    return last !== undefined && at instanceof JsonObject ? rights(at, last) : [];
}

/**
 * The names the list `name` of `root` holds, and none where it has none. RFC 9068 (section 2.2.3.1)
 * has them written as RFC 7643 writes a user's: each a text, or an object whose `value` is it. It is
 * `malformed` where it is no list, or an item is neither.
 */
function rights(root: JsonObject, name: string): readonly string[] {
    const list = root.member(name) ?? [];
    if (!Array.isArray(list)) {
        throw new Failure('malformed');
    }
    return list.map((item: Json) => {
        const named = item instanceof JsonObject ? item.member('value') : item;
        if (typeof named !== 'string') {
            throw new Failure('malformed');
        }
        return named;
    });
}
