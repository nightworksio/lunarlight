// A comment on an issue or a pull request, as each forge describes it, read from the JSON the forge
// writes it in.

import type { Node } from '@nightworksio/lunarlight-json';

import { Account } from './account.ts';
import type { Forge } from './forge.ts';
import type { End } from './listing.ts';
import type { Moment } from './moment.ts';
import { at, atAny, flag, items, maybe, maybeText, members, number, root, text } from './read.ts';

/** What a comment holds. */
export interface CommentFields {
    readonly id: number;
    readonly body: string;
    readonly author: Account | undefined;
    readonly url: string | undefined;
    readonly created: Moment;
    readonly updated: Moment | undefined;
    readonly system: boolean;
}

/** A comment on an issue or a pull request: GitHub's and Forgejo's comment, GitLab's note. */
export class Comment {
    readonly #of: CommentFields;

    private constructor(fields: CommentFields) {
        this.#of = fields;
    }

    /**
     * The comment that holds `fields`.
     *
     * @internal
     */
    static of(fields: CommentFields): Comment {
        return new Comment(fields);
    }

    /**
     * The comment `forge` answered with.
     *
     * @internal
     */
    static one(forge: Forge, body: string): Comment {
        return Comment.read(forge, root(body));
    }

    /**
     * The comments one page of `forge`'s lists, how many it lists, and where the listing stands
     * after it: Forgejo answers every comment in one page, as it pages none of them, and so it is
     * the last. GitLab lists the notes its system wrote of what was done, such as a push or a
     * label added, among those people wrote, and they are left out: they are nobody's comment.
     *
     * @internal
     */
    static page(forge: Forge, body: string): readonly [readonly Comment[], number, End] {
        const nodes = items(root(body));
        const comments = nodes
            .map((node) => Comment.read(forge, node))
            .filter((comment) => !comment.system());
        return [comments, nodes.length, forge === 'forgejo' ? 'last' : 'paged'];
    }

    /**
     * The comment `node` describes, as `forge` writes one.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Comment {
        const gitlab = forge === 'gitlab';
        const found = members(node);
        const read = {
            id: number(found, 'id'),
            body: maybeText(found, 'body'),
            author: Account.maybe(forge, maybe(found, gitlab ? 'author' : 'user')),
            url: gitlab ? undefined : maybeText(found, 'html_url'),
            created: text(found, 'created_at'),
            updated: maybeText(found, 'updated_at'),
            system: gitlab && flag(found, 'system'),
        };
        return new Comment({
            ...read,
            body: read.body ?? '',
            created: at(read.created),
            updated: atAny(read.updated),
        });
    }

    /** Its id, the forge's own. */
    id(): number {
        return this.#of.id;
    }

    /** Its text. */
    body(): string {
        return this.#of.body;
    }

    /** Who wrote it, where the forge names them. */
    author(): Account | undefined {
        return this.#of.author;
    }

    /** Its web page, on GitHub and Forgejo; GitLab names none for a note. */
    url(): string | undefined {
        return this.#of.url;
    }

    /** When it was written. */
    created(): Moment {
        return this.#of.created;
    }

    /** When it last changed, where the forge says. */
    updated(): Moment | undefined {
        return this.#of.updated;
    }

    /**
     * Whether GitLab's system wrote it, of something done to the issue or the merge request, such
     * as a push or a label added, and not someone's comment: GitHub and Forgejo have no such
     * comment.
     */
    system(): boolean {
        return this.#of.system;
    }
}
