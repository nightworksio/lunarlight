// Whose account a token is: its number, its login, the name it shows and the address its forge says
// is its own.
//
// A sign-in through a forge's OAuth hands back a token and says nothing of who signed in: GitHub's
// OAuth is not OpenID Connect, and its answer names no subject. So the account is asked for with
// the token itself, and its number is the subject, which stays the same where the login is renamed.
//
// An address is taken only where the forge itself marks it the account's own, and never otherwise,
// as an address a stranger typed is one they may claim an account by:
//
// - GitHub lists the account's addresses apart from the account, each with whether it is `primary`
//   and `verified`. GitHub verifies an address by a link it mails to it.
// - Forgejo lists them the same way. It marks an address verified by a link it mails where the
//   instance asks for confirmation; an instance that asks for none marks each address verified as
//   it is added.
// - GitLab writes the account's address beside `confirmed_at`, when it was confirmed, and `null`
//   where it was not. GitLab.com confirms an address by a link it mails; a self-managed GitLab whose
//   administrator asks for no confirmation confirms an address nobody proved theirs.
//
// So on a self-hosted GitLab or Forgejo the mark is as strong as the instance's settings, and a
// caller that trusts an address trusts whoever administers the instance it signed in at.

import { holdsControl, longerThan } from '@nightworksio/lunarlight-shared';
import {
    type Api,
    type Flow,
    type Forge,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
} from '@nightworksio/lunarlight-forge';
import { checked } from '@nightworksio/lunarlight-forge/family/answer';
import {
    type Members,
    atAny,
    given,
    items,
    malformed,
    maybeText,
    members,
    needFlag,
    number,
    root,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import { run } from '@nightworksio/lunarlight-http';

/**
 * The most bytes of an account's login that are read: GitLab's usernames are the longest, at 255
 * characters of ASCII.
 */
export const MOST_LOGIN = 255;

/**
 * The most bytes of the name an account shows that are read: 255 characters, the longest a forge
 * takes, in any script.
 */
export const MOST_DISPLAY_NAME = 1024;

/**
 * The most bytes of an address that are read: the longest a mail server takes, as RFC 5321 bounds a
 * path.
 */
export const MOST_EMAIL = 254;

/** The most addresses of an account that are asked for and read: one page of GitHub's. */
export const MOST_EMAILS = 100;

/**
 * The scopes a GitHub token needs for {@link identity}: `read:user` for the account, and
 * `user:email` for its addresses, which GitHub lists to no token without it.
 */
export const GITHUB_IDENTITY_SCOPES: readonly string[] = ['read:user', 'user:email'];

/**
 * The scope a GitLab token needs for {@link identity}: `read_user`, which reads the account with
 * its address.
 */
export const GITLAB_IDENTITY_SCOPES: readonly string[] = ['read_user'];

/**
 * The scope a Forgejo token needs for {@link identity}: `read:user`, which reads the account and
 * lists its addresses.
 */
export const FORGEJO_IDENTITY_SCOPES: readonly string[] = ['read:user'];

/**
 * The scopes a token of `forge`'s needs for {@link identity}, as the forge names them: what a
 * sign-in asks the forge for.
 *
 * Where it is asked, the endpoint a browser is sent to and the one a code is exchanged at, on the
 * forge's public host or on an instance of one's own, is what `forge.Instance` of
 * `@nightworksio/lunarlight-oauth/vendors` names for the same forge.
 */
export function identityScopes(forge: Forge): readonly string[] {
    if (forge === 'github') {
        return GITHUB_IDENTITY_SCOPES;
    }
    return forge === 'gitlab' ? GITLAB_IDENTITY_SCOPES : FORGEJO_IDENTITY_SCOPES;
}

/**
 * The account a token is: who signed in.
 *
 * Its login and its name are as the forge wrote them, texts their holder chose, so a caller shows
 * them as a stranger's.
 */
export class Identity {
    readonly #id: number;
    readonly #login: string;
    readonly #name: string | undefined;
    readonly #email: string | undefined;

    private constructor(
        id: number,
        login: string,
        name: string | undefined,
        email: string | undefined,
    ) {
        this.#id = id;
        this.#login = login;
        this.#name = name;
        this.#email = email;
    }

    /** @internal */
    static of(
        id: number,
        login: string,
        name: string | undefined,
        email: string | undefined,
    ): Identity {
        return new Identity(id, login, name, email);
    }

    /**
     * The forge's number of the account, which stays the same where the login is renamed: what a
     * caller keeps as the subject of a sign-in, beside the forge and the instance it is of.
     */
    id(): number {
        return this.#id;
    }

    /**
     * Its login, as the forge writes it: GitHub's and Forgejo's `login`, GitLab's `username`. Its
     * holder may rename it, and another account may take the name after.
     */
    login(): string {
        return this.#login;
    }

    /**
     * The name it shows, where it gave one: GitHub's and GitLab's `name`, Forgejo's `full_name`.
     */
    name(): string | undefined {
        return this.#name;
    }

    /**
     * Its primary address, where the forge marks it verified, and nothing otherwise: where the
     * account has none, where its primary address is not verified, and where the forge does not
     * say.
     */
    email(): string | undefined {
        return this.#email;
    }
}

/**
 * `written`, an address a forge marks verified, as one a caller may keep.
 *
 * A control character or a space in it would end a header it is written into, or part it in two, so
 * it is no address.
 *
 * @throws {ForgeError} `too_long` where it is longer than {@link MOST_EMAIL}, and `malformed` where
 *   it is empty, or holds a control character or a space
 */
function address(written: string): string {
    if (longerThan(written, MOST_EMAIL)) {
        throw new ForgeError('too_long');
    }
    if (written === '' || holdsControl(written) || written.includes(' ')) {
        throw malformed();
    }
    return written;
}

/**
 * GitLab's address of the account `found`, where it says when it was confirmed, and nothing where
 * it names none or says no time.
 *
 * @throws {ForgeError} `malformed` where the address is no text, or the time is not one
 */
function confirmedIn(found: Members): string | undefined {
    const written = maybeText(found, 'email');
    return atAny(maybeText(found, 'confirmed_at')) === undefined ? undefined : written;
}

/**
 * The account `body` holds, as `forge` answers the token's own: with its address on GitLab, where
 * it is confirmed, and with none on GitHub and Forgejo, which list an account's addresses apart.
 *
 * @throws {ForgeError} `malformed` where it is no account, its number is not a whole number of none
 *   or more, or the time its address was confirmed at is not one; `too_long` where its login is
 *   longer than {@link MOST_LOGIN} or its name than {@link MOST_DISPLAY_NAME}; and as
 *   {@link address} refuses an address that is taken
 */
function accountIn(forge: Forge, body: string): Identity {
    const found = members(root(body));
    const id = number(found, 'id');
    const login = text(found, forge === 'gitlab' ? 'username' : 'login');
    const name = given(maybeText(found, forge === 'forgejo' ? 'full_name' : 'name'));
    const written = forge === 'gitlab' ? confirmedIn(found) : undefined;
    if (
        longerThan(login, MOST_LOGIN) ||
        (name !== undefined && longerThan(name, MOST_DISPLAY_NAME))
    ) {
        throw new ForgeError('too_long');
    }
    return Identity.of(id, login, name, written === undefined ? undefined : address(written));
}

/**
 * The primary address among those `body` lists, where it is verified, and nothing where the account
 * has no primary address or it is not verified. No other address is taken in its place.
 *
 * @throws {ForgeError} `malformed` where it is no list of addresses, each with whether it is
 *   primary and verified, or marks more than one primary, as no account has two; `too_long` where
 *   it lists more than {@link MOST_EMAILS}; and as {@link address} refuses the address that is
 *   taken
 */
function primaryIn(body: string): string | undefined {
    const listed = items(root(body)).map((node) => {
        const found = members(node);
        return {
            email: text(found, 'email'),
            primary: needFlag(found, 'primary'),
            verified: needFlag(found, 'verified'),
        };
    });
    if (listed.length > MOST_EMAILS) {
        throw new ForgeError('too_long');
    }
    const primaries = listed.filter((one) => one.primary);
    if (primaries.length > 1) {
        throw malformed();
    }
    const [first] = primaries;
    return first?.verified === true ? address(first.email) : undefined;
}

/**
 * The flow that reads whose account its token is: the account, and on GitHub and Forgejo the list
 * of its addresses after it. It shows no token where it is printed.
 */
export class Identifying implements Flow<Identity> {
    readonly #forge: Forge;
    readonly #account: HttpRequest;
    readonly #emails: HttpRequest | undefined;
    #found: Identity | undefined;

    /**
     * The flow that asks `account` of `forge`, and then `emails` where the forge lists an
     * account's addresses apart.
     *
     * @internal
     */
    constructor(forge: Forge, account: HttpRequest, emails: HttpRequest | undefined) {
        this.#forge = forge;
        this.#account = account;
        this.#emails = emails;
    }

    start(): HttpRequest {
        this.#found = undefined;
        return this.#account;
    }

    /**
     * @throws {ForgeError} as the forge refuses either request: `unauthorized` a token it does not
     *   take, and `forbidden` or `answered` one without the scope, as each forge answers it;
     *   `malformed` where an answer is not the account or the list of addresses it should be, its
     *   number is not a whole number of none or more, an address taken is none, or two addresses
     *   are marked primary; and `too_long` where an answer, the login, the name, the address taken
     *   or the list of addresses is longer than is read
     */
    answer(response: HttpResponse): Step<Identity> {
        const body = checked(this.#forge, response);
        const found = this.#found;
        if (found !== undefined) {
            const email = primaryIn(body);
            return {
                act: 'done',
                found: Identity.of(found.id(), found.login(), found.name(), email),
            };
        }
        const account = accountIn(this.#forge, body);
        if (this.#emails === undefined) {
            return { act: 'done', found: account };
        }
        this.#found = account;
        return { act: 'send', request: this.#emails };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Identity> {
        return run(this, send);
    }
}

/**
 * The flow that reads whose account the token `api` asks with is: the account's number, its login,
 * the name it shows, and its primary address where the forge marks it verified. It is what a
 * sign-in that handed back a token and no subject is finished with.
 *
 * GitHub is asked for the account and then for its addresses, of which the one both `primary` and
 * `verified` is taken; Forgejo the same; and GitLab for the account alone, whose address is taken
 * where `confirmed_at` says when it was confirmed. At most {@link MOST_EMAILS} addresses are asked
 * for, so an account with more whose primary address is past them reads as one with none. The
 * token needs the scopes {@link identityScopes} names.
 *
 * A token read for one forge is bound to its hosts where it is read, with the secret's `onlyTo`, so
 * that an API written at another address carries it nowhere.
 */
export function identity(api: Api): Identifying {
    const forge = api.forge();
    const account = api.request('GET', `${api.base()}/user`);
    if (forge === 'gitlab') {
        return new Identifying(forge, account, undefined);
    }
    const sized = forge === 'github' ? `?per_page=${String(MOST_EMAILS)}` : '';
    return new Identifying(forge, account, api.request('GET', `${api.base()}/user/emails${sized}`));
}
