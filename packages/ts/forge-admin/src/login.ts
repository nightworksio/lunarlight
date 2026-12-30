// Whose account a token is, by its login alone: what a write that names its account, or a check of
// whom a CI job acts as, asks for without the account's addresses.
//
// `identity` asks GitHub and Forgejo for the account's addresses as well, which needs a scope a
// token for writing seldom has and which a job's token never has. So `login` asks one request
// alone: the account the token is, at `/user`. GitLab answers `/user` to no job token, and answers
// a job token's own job at `/job`, with the account whose job it is
// (<https://docs.gitlab.com/api/jobs/#retrieve-job-with-a-job-token>), so a GitLab job token is
// asked there.

import { longerThan } from '@nightworksio/lunarlight-shared';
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
import {
    given,
    maybeText,
    members,
    needed,
    number,
    root,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import { MOST_DISPLAY_NAME, MOST_LOGIN } from './identity.ts';

/**
 * The account a token is, by its number, its login and the name it shows, and none of its
 * addresses.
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

    /** @internal */
    static of(id: number, login: string, name: string | undefined): Login {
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
        const id = number(account, 'id');
        const login = text(account, this.#forge === 'gitlab' ? 'username' : 'login');
        const name = given(maybeText(account, this.#forge === 'forgejo' ? 'full_name' : 'name'));
        if (
            longerThan(login, MOST_LOGIN) ||
            (name !== undefined && longerThan(name, MOST_DISPLAY_NAME))
        ) {
            throw new ForgeError('too_long');
        }
        return { act: 'done', found: Login.of(id, login, name) };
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
