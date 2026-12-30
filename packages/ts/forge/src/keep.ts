// A comment or a pull request kept up to date: found by a marker it carries, edited in place, or
// made where there is none.

import { lower } from '@nightworksio/lunarlight-shared';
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
import { ForgeError } from './error.ts';
import { bodyOf } from './body.ts';
import { Comment } from './items.ts';
import type { Listing } from './listing.ts';
import { blank, marked } from './names.ts';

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
 * What was done to a kept item: `made` where no item carried the marker, `edited` where one did
 * and was edited to the text, `unchanged` where it held the text already and was left as it was.
 */
export type KeptAs = 'made' | 'edited' | 'unchanged';

/** What keeping an item came to: the item, a comment or a pull request, and what was done to it. */
export class Kept<T> {
    readonly #name: KeptAs;
    readonly #item: T;

    /** @internal */
    constructor(name: KeptAs, item: T) {
        this.#name = name;
        this.#item = item;
    }

    /** The item, as it is now. */
    item(): T {
        return this.#item;
    }

    /** What was done, as each language writes it. */
    name(): KeptAs {
        return this.#name;
    }
}

/**
 * What the flow that keeps an item reads of one it looks at: its id, the login of its author, its
 * text, where it has one, and whether the rest of it, a pull request's title and base, is as it is
 * kept.
 *
 * @internal
 */
export interface Seen {
    readonly id: number;
    readonly author: string | undefined;
    readonly text: string | undefined;
    readonly rest: boolean;
}

/**
 * How an item is kept: what the flow reads of one, how it reads one written, the request that
 * writes it, to the one of `id` where it edits one and as a new one where it does not, and whether
 * another's item stops one being made, as another's open pull request of a branch does.
 *
 * @internal
 */
export interface Keepable<T> {
    seen(item: T): Seen;
    read(forge: Forge, body: string): T;
    write(id: number | undefined): HttpRequest;
    readonly conflicts: boolean;
}

/** Where the flow of a kept item stands. */
type Stage = 'listing' | 'editing' | 'making';

/**
 * The flow that keeps an item up to date by a marker it carries: a comment on an issue or a pull
 * request, or a pull request of a branch. The first, in the order the forge lists them, that its
 * author wrote and that carries its marker is edited to its text, or left as it is where it holds
 * it already, and the listing is read no further; where none does, one is made. It finds nothing
 * where the forge has no such issue, pull request or repository, or shows none to the token.
 *
 * The marker is written at the end of the text, on a line of its own, as an HTML comment, which the
 * forges show nothing of. Anyone who may comment or open a pull request may write it too, so only
 * an item of the account the flow is told writes it, its login in any ASCII case, is taken for it:
 * a marker in anyone else's is passed over, and their item is never edited.
 *
 * Where the listing stops at the most items or pages its limits read, none is made, as the one
 * kept may be past them: that is `too_long`. A pull request is not made where another of its branch
 * is open, which the forge would refuse: that is `conflict`, and the other is left as it is.
 */
export class Keeping<T> implements Flow<Kept<T> | undefined> {
    readonly #repository: Repository;
    readonly #list: Listing<T>;
    readonly #author: string;
    readonly #marker: string;
    readonly #body: string;
    readonly #keepable: Keepable<T>;
    #stage: Stage = 'listing';

    /** @internal */
    constructor(
        repository: Repository,
        list: Listing<T>,
        author: string,
        marker: string,
        body: string,
        keepable: Keepable<T>,
    ) {
        this.#repository = repository;
        this.#list = list;
        this.#author = author;
        this.#marker = marker;
        this.#body = body;
        this.#keepable = keepable;
    }

    start(): HttpRequest {
        this.#stage = 'listing';
        return this.#list.start();
    }

    /**
     * @throws {ForgeError} `too_long` where none is kept within the most items or pages the listing
     *   reads; `conflict` where a pull request would be made where another of its branch is open;
     *   and where the forge refuses a page or the item written, or answers what is too long, not a
     *   listing or not the item
     */
    answer(response: HttpResponse): Step<Kept<T> | undefined> {
        const forge = this.#repository.forge();
        if (this.#stage !== 'listing') {
            const written = this.#keepable.read(forge, checked(forge, response));
            return {
                act: 'done',
                found: new Kept(this.#stage === 'editing' ? 'edited' : 'made', written),
            };
        }
        const step = this.#list.answer(response);
        if (step.act === 'send') {
            return this.#kept(this.#list.soFar()) ?? step;
        }
        const listed = step.found;
        if (listed === undefined) {
            return { act: 'done', found: undefined };
        }
        const kept = this.#kept(listed.items());
        if (kept !== undefined) {
            return kept;
        }
        if (!listed.whole()) {
            throw new ForgeError('too_long');
        }
        if (this.#keepable.conflicts && listed.items().length > 0) {
            throw new ForgeError('conflict');
        }
        this.#stage = 'making';
        return { act: 'send', request: this.#keepable.write(undefined) };
    }

    run(send: Send): Promise<Kept<T> | undefined> {
        return run(this, send);
    }

    /**
     * The step where one of `items` is the item kept: done where it holds what it is kept as
     * already, else the request that edits it; and none where none of them is it.
     */
    #kept(items: readonly T[]): Step<Kept<T> | undefined> | undefined {
        const kept = items.find((item) => this.#holds(this.#keepable.seen(item)));
        if (kept === undefined) {
            return undefined;
        }
        const seen = this.#keepable.seen(kept);
        if (seen.text === this.#body && seen.rest) {
            return { act: 'done', found: new Kept('unchanged', kept) };
        }
        this.#stage = 'editing';
        return { act: 'send', request: this.#keepable.write(seen.id) };
    }

    /**
     * Whether what was `seen` of an item is the one kept. A login is compared in any ASCII case:
     * each forge reads it so, and may answer it in a case other than the caller wrote, which would
     * have an item made anew on every run.
     */
    #holds(seen: Seen): boolean {
        return (
            seen.author !== undefined &&
            lower(seen.author) === lower(this.#author) &&
            seen.text?.includes(this.#marker) === true
        );
    }
}

/**
 * How a comment on what it is `on` is kept as `body` in `repository`: the request that writes the
 * text to the comment `id` where it edits one, and as a new comment where it does not.
 *
 * @internal
 */
export function keptComment(repository: Repository, on: On, body: string): Keepable<Comment> {
    return {
        seen: (comment) => ({
            id: comment.id(),
            author: comment.author()?.login(),
            text: comment.body(),
            rest: true,
        }),
        read: (forge, written) => Comment.one(forge, written),
        write: (id) => {
            const number = String(on.number);
            const notes = `${on.pull ? '/merge_requests/' : '/issues/'}${number}/notes`;
            let method: 'POST' | 'PUT' | 'PATCH' = 'POST';
            let tail = `/issues/${number}/comments`;
            if (repository.forge() === 'gitlab') {
                [method, tail] =
                    id === undefined ? ['POST', notes] : ['PUT', `${notes}/${String(id)}`];
            } else if (id !== undefined) {
                [method, tail] = ['PATCH', `/issues/comments/${String(id)}`];
            }
            return repository.api().request(method, repository.url() + tail, bodyOf({ body }));
        },
        conflicts: false,
    };
}

/**
 * `marker` as it is written, an HTML comment, where `author` and it may be held to.
 *
 * @throws {ForgeError} `bad_name` where `author` is blank, or `marker` is blank, longer than is
 *   read, on more than one line, holds `--`, `<` or `>`, or starts or ends with `-`
 *
 * @internal
 */
export function markerOf(author: string, marker: string): string {
    if (blank(author) || !marked(marker)) {
        throw new ForgeError('bad_name');
    }
    return `<!-- ${marker} -->`;
}
