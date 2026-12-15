// The comments on an issue or a pull request, listed whole: each with when it last changed, and
// GitLab's notes its system wrote of what was done kept among them and marked.

import {
    type Forge,
    Listing,
    type Moment,
    type On,
    type Repository,
} from '@nightworksio/lunarlight-forge';
import {
    type End,
    at,
    atAny,
    flag,
    items,
    maybe,
    maybeText,
    members,
    number,
    numbered,
    pageSize,
    root,
    text,
} from '@nightworksio/lunarlight-forge/family';

import { Identified } from './account.ts';
import type { Node } from './node.ts';

/** What a note holds. */
interface NoteFields {
    readonly id: number;
    readonly body: string;
    readonly author: Identified | undefined;
    readonly url: string | undefined;
    readonly created: Moment;
    readonly updated: Moment | undefined;
    readonly system: boolean;
}

/**
 * A comment on an issue or a pull request, as the forge lists it: GitHub's and Forgejo's comment,
 * GitLab's note, with when it last changed and whether GitLab's system wrote it.
 */
export class Note {
    readonly #of: NoteFields;

    private constructor(fields: NoteFields) {
        this.#of = fields;
    }

    /**
     * The comment `node` describes, as `forge` writes one.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Note {
        const gitlab = forge === 'gitlab';
        const found = members(node);
        const read = {
            id: number(found, 'id'),
            body: maybeText(found, 'body'),
            author: Identified.maybe(forge, maybe(found, gitlab ? 'author' : 'user')),
            url: gitlab ? undefined : maybeText(found, 'html_url'),
            created: text(found, 'created_at'),
            updated: maybeText(found, 'updated_at'),
            system: gitlab && flag(found, 'system'),
        };
        return new Note({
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

    /** Who wrote it, with the forge's number of them, where the forge names them. */
    author(): Identified | undefined {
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
     * Whether GitLab's system wrote it, of something done to the issue or the merge request, such as
     * a push or a label added, and not someone's comment: GitHub and Forgejo list no such comment.
     */
    system(): boolean {
        return this.#of.system;
    }
}

/**
 * The comments one page of `forge`'s lists, oldest first, how many it lists, and where the listing
 * stands after it: Forgejo answers every comment in one page, as it pages none of them, and so it is
 * the last.
 */
function page(forge: Forge, body: string): readonly [readonly Note[], number, End] {
    const notes = items(root(body)).map((node) => Note.read(forge, node));
    return [notes, notes.length, forge === 'forgejo' ? 'last' : 'paged'];
}

/**
 * The flow that lists every comment `on` an issue or a pull request of `repository`, the oldest
 * first: GitHub's and Forgejo's comments, and GitLab's notes, those its system wrote of what was
 * done among them, each marked by `Note.system`. Forgejo pages none of them.
 *
 * @throws {ForgeError} `bad_name` where the number is no whole number of none or more up to
 *   `MOST_NUMBER`
 */
export function comments(repository: Repository, on: On): Listing<Note> {
    const number = numbered(on.number);
    const size = String(pageSize(repository.api()));
    const notes = on.pull ? 'merge_requests' : 'issues';
    const tail = {
        github: `/issues/${number}/comments?per_page=${size}`,
        gitlab: `/${notes}/${number}/notes?sort=asc&order_by=created_at&per_page=${size}`,
        forgejo: `/issues/${number}/comments`,
    }[repository.forge()];
    return new Listing(repository.api(), repository.url() + tail, page);
}
