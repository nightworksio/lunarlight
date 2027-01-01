// An account by its login, its number and the name it shows: the one a token is, as a write that
// names its account, or a check of whom a CI job acts as, asks for without the account's addresses;
// or any other, asked for by its login or its number.
//
// `identity` asks GitHub and Forgejo for the account's addresses as well, which needs a scope a
// token for writing seldom has and which a job's token never has. So `login` asks one request
// alone: the account the token is, at `/user`. GitLab answers `/user` to no job token, and answers
// a job token's own job at `/job`, with the account whose job it is
// (<https://docs.gitlab.com/api/jobs/#retrieve-job-with-a-job-token>), so a GitLab job token is
// asked there.
//
// Any other account is read where each forge tells one: GitHub's at `/users/{username}` and
// `/user/{account_id}` (<https://docs.github.com/en/rest/users/users>), GitLab's at
// `/users?username=` and `/users/:id` (<https://docs.gitlab.com/api/users/>), and Forgejo's at
// `/users/{username}` and, by its number, `/users/search?uid=`, which its API description names
// (<https://codeberg.org/api/swagger>).

import { longerThan, lower } from '@nightworksio/lunarlight-shared';
import {
    type Api,
    type Flow,
    type Forge,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-forge';
import { checked } from '@nightworksio/lunarlight-forge/family/answer';
import { numbered, queried, segment } from '@nightworksio/lunarlight-forge/family/ask';
import {
    type Members,
    given,
    items,
    maybeText,
    members,
    needed,
    number,
    root,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import { MOST_DISPLAY_NAME, MOST_LOGIN } from './identity.ts';

/**
 * An account, the one a token is or one asked for, by its number, its login and the name it shows,
 * and none of its addresses.
 *
 * Its login and its name are as the forge wrote them, texts their holder chose, so a caller shows
 * them as a stranger's.
 */
export class Login {
    readonly #id: number;
    readonly #login: string;
    readonly #name: string | undefined;

    private constructor(id: number, login: string, name: string | undefined) {
        this.#id = id;
        this.#login = login;
        this.#name = name;
    }

    /**
     * The account `found` describes, as `forge` writes one.
     *
     * @throws {ForgeError} `too_long` where its login or its name is longer than is read
     * @internal
     */
    static read(forge: Forge, found: Members): Login {
        const id = number(found, 'id');
        const login = text(found, forge === 'gitlab' ? 'username' : 'login');
        const name = given(maybeText(found, forge === 'forgejo' ? 'full_name' : 'name'));
        if (
            longerThan(login, MOST_LOGIN) ||
            (name !== undefined && longerThan(name, MOST_DISPLAY_NAME))
        ) {
            throw new ForgeError('too_long');
        }
        return new Login(id, login, name);
    }

    /** The forge's number of the account, which stays the same where the login is renamed. */
    id(): number {
        return this.#id;
    }

    /** Its login, as the forge writes it: GitHub's and Forgejo's `login`, GitLab's `username`. */
    login(): string {
        return this.#login;
    }

    /** The name it shows, where it gave one: GitHub's and GitLab's `name`, Forgejo's `full_name`. */
    name(): string | undefined {
        return this.#name;
    }
}

/** The flow that reads whose account its token is, by its login: one request. It shows no token. */
export class ReadingLogin implements Flow<Login> {
    readonly #forge: Forge;
    readonly #job: boolean;
    readonly #request: HttpRequest;

    /**
     * The flow that asks `request` of `forge`, a GitLab job's own where `job` says so.
     *
     * @internal
     */
    constructor(forge: Forge, job: boolean, request: HttpRequest) {
        this.#forge = forge;
        this.#job = job;
        this.#request = request;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} as the forge refuses the request: `unauthorized` a token it does not
     *   take, and `forbidden` one that may not read its account, as GitHub answers an
     *   installation's token; `malformed` where the answer is not the account, or the job, it
     *   should be, or its number is not a whole number of none or more; and `too_long` where the
     *   answer, the login or the name is longer than is read
     */
    answer(response: HttpResponse): Step<Login> {
        const body = checked(this.#forge, response);
        const read = members(root(body));
        const account = this.#job ? members(needed(read, 'user')) : read;
        return { act: 'done', found: Login.read(this.#forge, account) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Login> {
        return run(this, send);
    }
}

/**
 * The flow that reads whose account the token `api` asks with is, by its number, its login and the
 * name it shows, in one request and without the account's addresses: the account at `/user`, or on
 * GitLab with a job token the job at `/job`, whose account it is.
 *
 * It needs a token that may read its own account: on GitHub one with `read:user`, or none for a
 * fine-grained token; GitHub answers an app installation's token, which a job's `GITHUB_TOKEN` is,
 * as `forbidden`, as it is no account's. On GitLab an access token with `read_user`, or a job
 * token; and on Forgejo one with `read:user`.
 */
export function login(api: Api): ReadingLogin {
    const forge = api.forge();
    const job = forge === 'gitlab' && api.jobToken();
    const tail = job ? 'job' : 'user';
    return new ReadingLogin(forge, job, api.request('GET', `${api.base()}/${tail}`));
}

/** Which account is asked for: the one of a login, or the one of a number. */
type Asked = { readonly login: string } | { readonly id: number };

/**
 * The flow that reads an account by its login or its number: it, or nothing where the forge has
 * none, or shows none to the token. It shows no token.
 */
export class ReadingAccount implements Flow<Login | undefined> {
    readonly #forge: Forge;
    readonly #asked: Asked;
    readonly #request: HttpRequest;

    /** @internal */
    constructor(api: Api, asked: Asked, tail: string) {
        this.#forge = api.forge();
        this.#asked = asked;
        this.#request = api.request('GET', `${api.base()}${tail}`);
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} as the forge refuses the request; `malformed` where the answer is no
     *   account or no list of them; and `too_long` where the answer, a login or a name is longer
     *   than is read
     */
    answer(response: HttpResponse): Step<Login | undefined> {
        if (response.status === 404) {
            return { act: 'done', found: undefined };
        }
        const read = root(checked(this.#forge, response));
        if (this.#forge === 'gitlab' && 'login' in this.#asked) {
            return { act: 'done', found: this.#among(read) };
        }
        if (this.#forge === 'forgejo' && 'id' in this.#asked) {
            return { act: 'done', found: this.#among(needed(members(read), 'data')) };
        }
        return { act: 'done', found: Login.read(this.#forge, members(read)) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Login | undefined> {
        return run(this, send);
    }

    /**
     * The account asked for among those `listed`, as GitLab and Forgejo answer a search: never
     * another, as a search that is not taken as it was asked lists everybody. Every forge takes a
     * login for the same in either case, and a login is ASCII.
     */
    #among(listed: Parameters<typeof items>[0]): Login | undefined {
        const asked = this.#asked;
        const read = items(listed).map((node) => Login.read(this.#forge, members(node)));
        return read.find((found) =>
            'id' in asked ? found.id() === asked.id : lower(found.login()) === lower(asked.login),
        );
    }
}

/**
 * The flow that reads the account of the login `name`, in either case: its number, which stays the
 * same where it is renamed, its login as the forge writes it, and the name it shows. On GitHub and
 * Forgejo it may be an organization's too.
 *
 * Each forge shows a token the accounts it may see, and a self-managed GitLab shows none to no
 * token.
 *
 * @throws {ForgeError} `bad_name` where `name` is empty, `.` or `..`, longer than is read, or holds
 *   a `/`
 */
export function account(api: Api, name: string): ReadingAccount {
    if (name.includes('/')) {
        throw new ForgeError('bad_name');
    }
    const named = segment(name);
    const tail = api.forge() === 'gitlab' ? `/users?username=${queried(name)}` : `/users/${named}`;
    return new ReadingAccount(api, { login: name }, tail);
}

/**
 * The flow that reads the account numbered `id`, as {@link account} reads one by its login: what a
 * caller that kept an account's number asks for its login by, which may have been renamed since.
 *
 * @throws {ForgeError} `bad_name` where `id` is no whole number of none or more up to `MOST_NUMBER`
 */
export function accountById(api: Api, id: number): ReadingAccount {
    const named = numbered(id);
    const tail = {
        github: `/user/${named}`,
        gitlab: `/users/${named}`,
        forgejo: `/users/search?uid=${named}`,
    }[api.forge()];
    return new ReadingAccount(api, { id }, tail);
}
