// The forges, the limits a forge's answers are read within, and the tokens it takes.

import { inspectedAs, type Secret } from '@nightworksio/lunarlight-secret';

import { ForgeError } from './error.ts';

/**
 * GitHub's own REST API. A GitHub Enterprise Server's is at `https://<host>/api/v3`, and a GHE.com
 * tenant's at `https://api.<tenant>.ghe.com`.
 */
export const GITHUB_API = 'https://api.github.com';

/** GitLab.com's REST API. A self-managed GitLab's is at `https://<host>/api/v4`, under any relative root it is served at. */
export const GITLAB_API = 'https://gitlab.com/api/v4';

/** Codeberg's API, the Forgejo most projects are on. Another Forgejo's, or a Gitea's, is at `https://<host>/api/v1`. */
export const CODEBERG_API = 'https://codeberg.org/api/v1';

/** The version of GitHub's REST API the requests are written against, which each names, so that GitHub answers them as that version does. */
export const GITHUB_VERSION = '2022-11-28';

/** The media type GitHub's REST API answers JSON in. */
export const GITHUB_MEDIA = 'application/vnd.github+json';

/**
 * Who asks, where the caller names no one: GitHub refuses a request that does not say, and the
 * others can only complain to a sender they can name.
 */
export const AGENT = 'lunarlight-forge';

/** The most items a page asks for: GitHub and GitLab list no more. */
export const MOST_PAGE = 100;

/**
 * How many items a page of Forgejo's asks for, where the caller sets no other: Forgejo and Gitea
 * list at most 50 unless their operator raised it.
 */
export const FORGEJO_PAGE = 50;

/** The most items a listing reads, where the caller sets no other. */
export const MOST_ITEMS = 1_000;

/**
 * The most pages a listing reads, where the caller sets no other. A page of issues on GitHub may
 * hold nothing but pull requests, which are left out, so the items alone do not bound the pages.
 */
export const MOST_PAGES = 100;

/** The most bytes of an answer read, where the caller sets no other. A page of a hundred pull requests runs to a megabyte or two. */
export const MOST_ANSWER_BYTES: number = 8 << 20;

/**
 * A forge, by its name in every language: GitHub, a GitHub Enterprise Server or a GHE.com tenant
 * (`github`); GitLab.com or a self-managed GitLab (`gitlab`); Forgejo, such as Codeberg, or Gitea,
 * whose API is the same for what is asked here (`forgejo`). The names are those of the Rust
 * crates' one `Forge`, `lunarlight-gitconfig`'s, which every component names a forge by.
 */
export type Forge = 'github' | 'gitlab' | 'forgejo';

/** Every forge, in the order Rust lists them. */
export const FORGES: readonly Forge[] = ['github', 'gitlab', 'forgejo'];

/** The forge `name` names, where it names one. */
export function forgeNamed(name: string): Forge | undefined {
    return FORGES.find((forge) => forge === name);
}

/** The API of the public instance of `forge`. */
export function publicApi(forge: Forge): string {
    switch (forge) {
        case 'github':
            return GITHUB_API;
        case 'gitlab':
            return GITLAB_API;
        case 'forgejo':
            return CODEBERG_API;
    }
}

/** How many items a page of `forge` asks for where the caller sets no other. */
export function pageOf(forge: Forge): number {
    return forge === 'forgejo' ? FORGEJO_PAGE : MOST_PAGE;
}

/** The query parameter that sizes a page on `forge`. */
export function sizedBy(forge: Forge): string {
    return forge === 'forgejo' ? 'limit' : 'per_page';
}

/**
 * Refuses a call that GitHub alone takes, where `forge` is another: its apps, its secrets sealed by
 * the caller and the rest the other forges have no word for.
 *
 * @throws {ForgeError} `unsupported` where it is not
 *
 * @internal
 */
export function githubAlone(forge: Forge): void {
    if (forge !== 'github') {
        throw new ForgeError('unsupported');
    }
}

/** Which items a listing asks for: the open ones, or every one, open or not. */
export type Which = 'open' | 'all';

/** What `state` in the query is for `which`, on `forge`. */
export function stateOf(which: Which, forge: Forge): string {
    return which === 'open' && forge === 'gitlab' ? 'opened' : which;
}

/**
 * Whether an issue or a pull request is open (GitHub's and Forgejo's `open`, GitLab's `opened`,
 * and a GitLab merge request's `locked`, which it is for the moment it is merged), closed, and
 * for a pull request not merged, or merged.
 */
export type State = 'open' | 'closed' | 'merged';

/**
 * What a forge's answers are read within: how many items a page of a listing asks for, how many
 * items and pages of a listing are read, how many bytes of an answer, and whether a listing ends at
 * a next page outside the API.
 */
export class Limits {
    readonly #page: number | undefined;
    readonly #items: number;
    readonly #pages: number;
    readonly #answer: number;
    readonly #outside: boolean;

    /**
     * Limits of `page` items asked for on each page of a listing, at least one and at most
     * {@link MOST_PAGE}, or the forge's own number where it is left out; at most `items` of a
     * listing and `pages` of its pages read, each at least one; at most `answer` bytes of an answer
     * read; and a listing ended at a next page outside the API where `outside` says, as
     * {@link Limits.stopOutside} does.
     */
    constructor(
        page?: number,
        items: number = MOST_ITEMS,
        pages: number = MOST_PAGES,
        answer: number = MOST_ANSWER_BYTES,
        outside = false,
    ) {
        this.#page = page === undefined ? undefined : Math.min(Math.max(page, 1), MOST_PAGE);
        this.#items = Math.max(items, 1);
        this.#pages = Math.max(pages, 1);
        this.#answer = Math.max(answer, 0);
        this.#outside = outside;
    }

    /** The same limits, asking for `items` on each page of a listing: at least one, and at most {@link MOST_PAGE}. */
    page(items: number): Limits {
        return new Limits(items, this.#items, this.#pages, this.#answer, this.#outside);
    }

    /** The same limits, reading at most `items` of a listing, and at least one. */
    items(items: number): Limits {
        return new Limits(this.#page, items, this.#pages, this.#answer, this.#outside);
    }

    /** The same limits, reading at most `pages` of a listing, and at least one. */
    pages(pages: number): Limits {
        return new Limits(this.#page, this.#items, pages, this.#answer, this.#outside);
    }

    /** The same limits, reading at most `bytes` of an answer. */
    answer(bytes: number): Limits {
        return new Limits(this.#page, this.#items, this.#pages, bytes, this.#outside);
    }

    /**
     * The same limits, a listing ending at a page whose next page is outside the API, as one that is
     * not whole, in place of refusing it as `elsewhere`: for a caller that reads what a forge lists
     * below its API and takes a listing cut there for one cut at its limits. Nothing is asked of
     * that page, as the token would go with it. A `Link` that cannot be read is refused all the
     * same, as `bad_link`: it says nothing of where the next page is.
     */
    stopOutside(): Limits {
        return new Limits(this.#page, this.#items, this.#pages, this.#answer, true);
    }

    /** Whether a listing ends at a next page outside the API, as {@link Limits.stopOutside} says. */
    stopsOutside(): boolean {
        return this.#outside;
    }

    /** How many items a page of `forge`'s asks for. */
    pageOn(forge: Forge): number {
        return this.#page ?? pageOf(forge);
    }

    /**
     * The most items a page of a listing asks for, where it is set; `undefined` for each forge's
     * own number, which {@link Limits.pageOn} answers.
     */
    mostPage(): number | undefined {
        return this.#page;
    }

    /** The most items of a listing read. */
    mostItems(): number {
        return this.#items;
    }

    /** The most pages of a listing read. */
    mostPages(): number {
        return this.#pages;
    }

    /** The most bytes of an answer read. */
    mostAnswer(): number {
        return this.#answer;
    }
}

/**
 * A token a forge is asked with. Its secret is a `Secret`, so it is never shown where the token is
 * printed, and the token's JSON and what Node's inspector prints say whether it is a job's and
 * nothing more.
 */
export class Token {
    /** Whether it is a CI job's own token, which GitLab takes in a header of its own. */
    readonly job: boolean;
    /** The token itself. */
    readonly secret: Secret;

    private constructor(job: boolean, secret: Secret) {
        this.job = job;
        this.secret = secret;
    }

    /**
     * A personal, project, OAuth or app installation access token: sent as a bearer token to
     * GitHub and GitLab, and as `token` to Forgejo, as each documents.
     */
    static access(secret: Secret): Token {
        return new Token(false, secret);
    }

    /**
     * A CI job's own token, such as `GITHUB_TOKEN` or GitLab's `CI_JOB_TOKEN`: sent as GitLab's
     * `JOB-TOKEN` header there, which is how GitLab takes one, and as an access token elsewhere. A
     * job token reaches only what the forge lets jobs reach.
     */
    static job(secret: Secret): Token {
        return new Token(true, secret);
    }

    /** Whether it is a job's, and its secret's redaction: its JSON, and what Node's inspector prints. */
    toJSON(): { readonly job: boolean; readonly secret: string } {
        return { job: this.job, secret: this.secret.redacted() };
    }
}

inspectedAs(Token, 'Token', (one) => one.toJSON());
