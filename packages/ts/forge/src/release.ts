// A release, as each forge describes it, read from the JSON the forge writes it in.

import { Stamped } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import { type Weighed, weighed } from './account.ts';
import type { Forge } from './forge.ts';
import type { Moment } from './moment.ts';
import { atAny, flag, maybeFlag, maybeText, members, needed, root, text } from './read.ts';

/** What a release holds. */
interface ReleaseFields {
    readonly tag: string;
    readonly name: string | undefined;
    readonly body: string | undefined;
    readonly draft: boolean;
    readonly prerelease: boolean | undefined;
    readonly upcoming: boolean | undefined;
    readonly url: string;
    readonly created: Moment | undefined;
    readonly published: Moment | undefined;
}

/** A release, as any of the forges describes it. */
export class Release {
    readonly #of: ReleaseFields;

    private constructor(fields: ReleaseFields) {
        this.#of = fields;
    }

    /** The release `node` describes, as `forge` writes one. */
    static read(forge: Forge, node: Node): Release {
        if (forge === 'gitlab') {
            const found = members(node);
            const read = {
                tag: text(found, 'tag_name'),
                name: maybeText(found, 'name'),
                body: maybeText(found, 'description'),
                created: maybeText(found, 'created_at'),
                released: maybeText(found, 'released_at'),
                upcoming: maybeFlag(found, 'upcoming_release'),
                url: text(members(needed(found, '_links')), 'self'),
            };
            return new Release({
                tag: read.tag,
                name: read.name,
                body: read.body,
                draft: false,
                prerelease: undefined,
                upcoming: read.upcoming,
                url: read.url,
                created: atAny(read.created),
                published: atAny(read.released),
            });
        }
        const found = members(node);
        const read = {
            tag: text(found, 'tag_name'),
            name: maybeText(found, 'name'),
            body: maybeText(found, 'body'),
            draft: flag(found, 'draft'),
            prerelease: flag(found, 'prerelease'),
            url: text(found, 'html_url'),
            created: maybeText(found, 'created_at'),
            published: maybeText(found, 'published_at'),
        };
        return new Release({
            ...read,
            upcoming: undefined,
            created: atAny(read.created),
            published: atAny(read.published),
        });
    }

    /** Made by forge and the packages of its families, of what a forge answered. */
    static of(fields: ReleaseFields): Release {
        return new Release(fields);
    }

    /**
     * Each release one page of `forge`'s lists, as a poll weighs it: by its tag, and when it was
     * published, else made.
     *
     * @internal
     */
    static weighed(forge: Forge, body: string): readonly Weighed<Release>[] {
        return weighed(forge, body, (on, node) => {
            const release = Release.read(on, node);
            const when = release.published() ?? release.created();
            return [new Stamped(release.tag(), when?.epochNanoseconds), release];
        });
    }

    /**
     * The release `forge` answered with.
     *
     * @internal
     */
    static one(forge: Forge, body: string): Release {
        return Release.read(forge, root(body));
    }

    /** The tag it is of. */
    tag(): string {
        return this.#of.tag;
    }

    /** Its name, where it has one. */
    name(): string | undefined {
        return this.#of.name;
    }

    /** Its notes, where it has any. */
    body(): string | undefined {
        return this.#of.body;
    }

    /** Whether it is a draft, which only those who may push see. Never on GitLab, which has none. */
    draft(): boolean {
        return this.#of.draft;
    }

    /** Whether it is marked a pre-release, on GitHub and Forgejo; nothing on GitLab, which marks none, and leaves it to the tag to say. */
    prerelease(): boolean | undefined {
        return this.#of.prerelease;
    }

    /**
     * Whether it is to come, on GitLab: a release whose `released_at` is still ahead, as GitLab
     * marks one, which is published and not a draft. Nothing on GitHub and Forgejo, which mark
     * none, and where GitLab does not say.
     */
    upcoming(): boolean | undefined {
        return this.#of.upcoming;
    }

    /** Its web page. */
    url(): string {
        return this.#of.url;
    }

    /** When it was made, where the forge says. */
    created(): Moment | undefined {
        return this.#of.created;
    }

    /** When it was published: GitHub's and Forgejo's `published_at`, none for a draft; GitLab's `released_at`, which may be to come. */
    published(): Moment | undefined {
        return this.#of.published;
    }
}
