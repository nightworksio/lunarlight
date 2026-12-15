// A comment kept up to date: found by a marker it carries, edited in place, or made where there is
// none.

import { lower } from '@nightworksio/lunarlight-bytes';
import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-http';

import type { Forge } from './forge.ts';
import type { Repository } from './repository.ts';
import { checked } from './answer.ts';
import { bodyOf } from './body.ts';
import { Comment } from './items.ts';
import type { Listing } from './listing.ts';

/** What a kept comment is on: an issue, or a pull request, GitLab's merge request, by its number. */
export class On {
    /** Whether it is a pull request. */
    readonly pull: boolean;
    /** Its number. */
    readonly number: number;

    private constructor(pull: boolean, number: number) {
        this.pull = pull;
        this.number = number;
    }

    /** The issue `number`. */
    static issue(number: number): On {
        return new On(false, number);
    }

    /** The pull request `number`, GitLab's merge request. */
    static pull(number: number): On {
        return new On(true, number);
    }
}

/**
 * The path below a repository of the comments `on` an issue or a pull request, its number `number`
 * already checked, oldest first, `size` at a time where the forge pages them.
 *
 * @internal
 */
export function commentsAt(forge: Forge, on: On, number: string, size: string): string {
    if (forge === 'gitlab') {
        const notes = on.pull ? 'merge_requests' : 'issues';
        return `/${notes}/${number}/notes?sort=asc&order_by=created_at&per_page=${size}`;
    }
    const paged = forge === 'github' ? `?per_page=${size}` : '';
    return `/issues/${number}/comments${paged}`;
}

/**
 * What was done to a kept comment: `made` where no comment carried the marker, `edited` where one
 * did and was edited to the text, `unchanged` where it held the text already and was left as it
 * was.
 */
export type KeptAs = 'made' | 'edited' | 'unchanged';

/** What keeping a comment came to: the comment, and what was done to it. */
export class Kept {
    readonly #name: KeptAs;
    readonly #comment: Comment;

    /** @internal */
    constructor(name: KeptAs, comment: Comment) {
        this.#name = name;
        this.#comment = comment;
    }

    /** The comment, as it is now. */
    comment(): Comment {
        return this.#comment;
    }

    /** What was done, as each language writes it. */
    name(): KeptAs {
        return this.#name;
    }
}

/** Where the flow of a kept comment stands. */
type Stage = 'listing' | 'editing' | 'making';

/**
 * The flow that keeps a comment on an issue or a pull request up to date: the first, oldest first,
 * that its author wrote and that carries its marker is edited to its text, or left as it is where
 * it holds it already, and where none does within the limits its comments are listed within, one
 * is made. It finds nothing where the forge has no such issue, pull request or repository, or shows
 * none to the token.
 *
 * The marker is written at the end of the text, on a line of its own, as an HTML comment, which the
 * forges show nothing of. Anyone who may comment may write it too, so only a comment of the account
 * the flow is told writes it, its login in any ASCII case, is taken for it: a marker in anyone
 * else's is passed over, and their comment is never edited.
 */
export class Keeping implements Flow<Kept | undefined> {
    readonly #repository: Repository;
    readonly #on: On;
    readonly #author: string;
    readonly #marker: string;
    readonly #body: string;
    readonly #list: Listing<Comment>;
    #stage: Stage = 'listing';

    /** @internal */
    constructor(
        repository: Repository,
        on: On,
        author: string,
        marker: string,
        body: string,
        list: Listing<Comment>,
    ) {
        this.#repository = repository;
        this.#on = on;
        this.#author = author;
        this.#marker = marker;
        this.#body = body;
        this.#list = list;
    }

    start(): HttpRequest {
        this.#stage = 'listing';
        return this.#list.start();
    }

    /**
     * @throws {ForgeError} where the forge refuses a page of comments or the comment written, or
     *   answers what is too long, not a listing or not a comment
     */
    answer(response: HttpResponse): Step<Kept | undefined> {
        const forge = this.#repository.forge();
        if (this.#stage !== 'listing') {
            const written = Comment.one(forge, checked(forge, response));
            return {
                act: 'done',
                found: new Kept(this.#stage === 'editing' ? 'edited' : 'made', written),
            };
        }
        const step = this.#list.answer(response);
        if (step.act === 'send') {
            return step;
        }
        if (step.found === undefined) {
            return { act: 'done', found: undefined };
        }
        const kept = step.found.items().find((comment) => this.#holds(comment));
        if (kept?.body() === this.#body) {
            return { act: 'done', found: new Kept('unchanged', kept) };
        }
        this.#stage = kept === undefined ? 'making' : 'editing';
        return { act: 'send', request: this.#write(kept?.id()) };
    }

    run(send: Send): Promise<Kept | undefined> {
        return run(this, send);
    }

    /**
     * Whether `comment` is the one kept. A login is compared in any ASCII case: each forge reads it
     * so, and may answer it in a case other than the caller wrote, which would have a comment made
     * anew on every run.
     */
    #holds(comment: Comment): boolean {
        const login = comment.author()?.login();
        return (
            login !== undefined &&
            lower(login) === lower(this.#author) &&
            comment.body().includes(this.#marker)
        );
    }

    /**
     * The request that writes the text: to the comment `id` where it edits one, and as a new
     * comment where it does not.
     */
    #write(id: number | undefined): HttpRequest {
        const number = String(this.#on.number);
        const notes = `${this.#on.pull ? '/merge_requests/' : '/issues/'}${number}/notes`;
        let method: 'POST' | 'PUT' | 'PATCH' = 'POST';
        let tail = `/issues/${number}/comments`;
        if (this.#repository.forge() === 'gitlab') {
            [method, tail] = id === undefined ? ['POST', notes] : ['PUT', `${notes}/${String(id)}`];
        } else if (id !== undefined) {
            [method, tail] = ['PATCH', `/issues/comments/${String(id)}`];
        }
        const repository = this.#repository;
        return repository
            .api()
            .request(method, repository.url() + tail, bodyOf({ body: this.#body }));
    }
}
