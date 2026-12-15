// A comment on an issue or a pull request, as each forge describes it, read from the JSON the forge
// writes it in.

import type { Node } from '@nightworksio/lunarlight-json';

import { Account } from './account.ts';
import type { Forge } from './forge.ts';
import type { End } from './listing.ts';
import type { Moment } from './moment.ts';
import { at, flag, items, maybe, maybeText, members, number, root, text } from './read.ts';

/** A comment on an issue or a pull request: GitHub's and Forgejo's comment, GitLab's note. */
export class Comment {
    readonly #id: number;
    readonly #body: string;
    readonly #author: Account | undefined;
    readonly #url: string | undefined;
    readonly #created: Moment;

    private constructor(
        id: number,
        body: string,
        author: Account | undefined,
        url: string | undefined,
        created: Moment,
    ) {
        this.#id = id;
        this.#body = body;
        this.#author = author;
        this.#url = url;
        this.#created = created;
    }

    /**
     * The comment `forge` answered with.
     *
     * @internal
     */
    static one(forge: Forge, body: string): Comment {
        return Comment.read(forge, root(body))[0];
    }

    /**
     * The comments one page of `forge`'s comments on an issue or a pull request lists, oldest
     * first, GitLab's notes the system wrote of what was done left out; how many it lists in all;
     * and where the listing stands after it. Forgejo answers every comment in one page, as it pages
     * none of them, and so it is the last.
     *
     * @internal
     */
    static page(forge: Forge, body: string): readonly [readonly Comment[], number, End] {
        const nodes = items(root(body));
        const comments = nodes
            .map((node) => Comment.read(forge, node))
            .filter(([, system]) => !system)
            .map(([comment]) => comment);
        return [comments, nodes.length, forge === 'forgejo' ? 'last' : 'paged'];
    }

    /** The comment `node` describes, as `forge` writes one, and whether it is a note GitLab's system wrote. */
    static read(forge: Forge, node: Node): readonly [Comment, boolean] {
        const gitlab = forge === 'gitlab';
        const found = members(node);
        const read = {
            id: number(found, 'id'),
            text: maybeText(found, 'body'),
            author: Account.maybe(forge, maybe(found, gitlab ? 'author' : 'user')),
            url: gitlab ? undefined : maybeText(found, 'html_url'),
            created: text(found, 'created_at'),
        };
        const system = gitlab && flag(found, 'system');
        const comment = new Comment(
            read.id,
            read.text ?? '',
            read.author,
            read.url,
            at(read.created),
        );
        return [comment, system];
    }

    /** Its id, the forge's own. */
    id(): number {
        return this.#id;
    }

    /** Its text. */
    body(): string {
        return this.#body;
    }

    /** Who wrote it, where the forge names them. */
    author(): Account | undefined {
        return this.#author;
    }

    /** Its web page, on GitHub and Forgejo; GitLab names none for a note. */
    url(): string | undefined {
        return this.#url;
    }

    /** When it was written. */
    created(): Moment {
        return this.#created;
    }
}
