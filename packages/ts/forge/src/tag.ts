// A repository's tags: listed, and read one at a time with what an annotated tag says of itself.

import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    isSegmentValue,
    run,
} from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import type { Page } from './account.ts';
import { checked } from './answer.ts';
import { fullSha } from './branch.ts';
import { ForgeError } from './error.ts';
import { pathSegments } from './files.ts';
import { type Forge, sizedBy } from './forge.ts';
import { Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import { blank, segment } from './names.ts';
import {
    atAny,
    items,
    malformed,
    maybe,
    maybeText,
    members,
    needed,
    root,
    text,
} from './read.ts';
import type { Repository } from './repository.ts';

/** A tag, as any of the forges describes it. */
export class Tag {
    readonly #name: string;
    readonly #commit: string;
    readonly #message: string | undefined;
    readonly #created: Moment | undefined;

    /** @internal */
    constructor(
        name: string,
        commit: string,
        message: string | undefined,
        created: Moment | undefined,
    ) {
        this.#name = name;
        this.#commit = commit;
        this.#message = message;
        this.#created = created;
    }

    /** Its name. */
    name(): string {
        return this.#name;
    }

    /** The sha of the commit it points at, through any tag object between. */
    commit(): string {
        return this.#commit;
    }

    /**
     * What an annotated tag says, where it says more than white space: a lightweight tag says
     * nothing, and GitHub's listing names no tag's message.
     */
    message(): string | undefined {
        return this.#message;
    }

    /**
     * When an annotated tag was made, where the forge says: GitLab's `created_at`, and the date of
     * its tagger where it is read one at a time from GitHub or Forgejo. A lightweight tag is a name
     * for a commit, made at no time of its own.
     */
    created(): Moment | undefined {
        return this.#created;
    }
}

/** `message`, where it holds more than white space. */
function worded(message: string | undefined): string | undefined {
    return message === undefined || blank(message) ? undefined : message;
}

/** The sha of the commit a tag of GitHub and Forgejo names as `commit`. */
function hubCommit(found: ReadonlyMap<string, Node>): string {
    return text(members(needed(found, 'commit'), ['sha']), 'sha');
}

/** A tag, as GitHub lists it. */
function hubTag(node: Node): Tag {
    const found = members(node, ['name', 'commit']);
    return new Tag(text(found, 'name'), hubCommit(found), undefined, undefined);
}

/**
 * A tag, as Forgejo describes it: its `id` is its tag object's, or the commit's for a lightweight
 * tag.
 */
interface JoTag {
    readonly name: string;
    readonly message: string | undefined;
    readonly id: string;
    readonly commit: string;
}

/** The tag Forgejo describes as `node`. */
function joTag(node: Node): JoTag {
    const found = members(node, ['name', 'message', 'id', 'commit']);
    return {
        name: text(found, 'name'),
        message: maybeText(found, 'message'),
        id: text(found, 'id'),
        commit: hubCommit(found),
    };
}

/** Whether Forgejo's `tag` is annotated: its id is a tag object's, not its commit's. */
function annotated(tag: JoTag): boolean {
    return tag.id !== tag.commit;
}

/** The tag Forgejo's `tag` is. */
function joRead(tag: JoTag): Tag {
    // Forgejo writes a lightweight tag's commit's message as its own.
    const message = annotated(tag) ? worded(tag.message) : undefined;
    return new Tag(tag.name, tag.commit, message, undefined);
}

/** A tag, as GitLab describes it. */
function labTag(node: Node): Tag {
    const found = members(node, ['name', 'message', 'created_at', 'commit']);
    const read = {
        name: text(found, 'name'),
        message: maybeText(found, 'message'),
        created: maybeText(found, 'created_at'),
        commit: text(members(needed(found, 'commit'), ['id']), 'id'),
    };
    return new Tag(read.name, read.commit, worded(read.message), atAny(read.created));
}

/** What a reference or a tag object points at, as GitHub and Forgejo name it. */
interface Pointed {
    readonly kind: string;
    readonly sha: string;
}

/** What `node`, a reference's or a tag object's `object`, points at. */
function pointed(node: Node): Pointed {
    const found = members(node, ['type', 'sha']);
    return { kind: text(found, 'type'), sha: text(found, 'sha') };
}

/** An annotated tag's object, as GitHub and Forgejo describe it. */
interface TagObject {
    readonly message: string | undefined;
    readonly date: string | undefined;
    readonly object: Pointed;
}

/** The tag object `body` describes. */
function tagObject(body: string): TagObject {
    const found = members(root(body), ['message', 'tagger', 'object']);
    const message = maybeText(found, 'message');
    const tagger = maybe(found, 'tagger');
    const date = tagger === undefined ? undefined : maybeText(members(tagger, ['date']), 'date');
    return { message, date, object: pointed(needed(found, 'object')) };
}

/** What a commit is named in a reference and a tag object. */
const COMMIT = 'commit';

/** What a tag object is named in a reference and a tag object. */
const TAG = 'tag';

/** The tags one page of `forge`'s lists, and how many. */
function page(forge: Forge, body: string): Page<Tag> {
    const listed = items(root(body));
    const read = { github: hubTag, gitlab: labTag, forgejo: (node: Node) => joRead(joTag(node)) };
    return [listed.map(read[forge]), listed.length];
}

/**
 * Where a {@link Tagging} stands: the tag, or on GitHub its reference, is read; or a tag object
 * is, the `followed`th, the tag's message and date kept from the first, and on Forgejo the commit
 * it points at, which its listing names.
 */
type Stage =
    | { readonly at: 'named' }
    | { readonly at: 'object'; readonly followed: number; readonly kept: Tag | undefined };

/** Where a {@link Tagging} stands before its first answer. */
const NAMED: Stage = { at: 'named' };

/**
 * The flow that reads one tag: it, or nothing where there is none.
 *
 * GitHub names a tag by its reference alone, which points at a commit for a lightweight tag or at
 * a tag object for an annotated one, whose message and date are read from it, followed to the
 * commit it points at. Forgejo names the commit, and its tag object is read for its date.
 */
export class Tagging implements Flow<Tag | undefined> {
    readonly #repository: Repository;
    readonly #name: string;
    readonly #first: HttpRequest;
    #stage: Stage = NAMED;

    /** @internal */
    constructor(repository: Repository, name: string, first: HttpRequest) {
        this.#repository = repository;
        this.#name = name;
        this.#first = first;
    }

    start(): HttpRequest {
        this.#stage = NAMED;
        return this.#first;
    }

    /**
     * @throws {ForgeError} where the forge refuses, or answers what is too long or not the tag;
     *   and `malformed` where GitHub's reference points at what is neither a commit nor a tag
     *   object, a tag object is named by what is not a full sha, or a tag object points at a tag
     *   object past as many as the most pages of a listing
     */
    answer(response: HttpResponse): Step<Tag | undefined> {
        const forge = this.#repository.forge();
        const stage = this.#stage;
        this.#stage = NAMED;
        if (stage.at === 'named' && response.status === 404) {
            return { act: 'done', found: undefined };
        }
        const body = checked(forge, response);
        if (stage.at === 'object') {
            return this.#followed(tagObject(body), stage.followed, stage.kept);
        }
        if (forge === 'gitlab') {
            return { act: 'done', found: labTag(root(body)) };
        }
        if (forge === 'forgejo') {
            const listed = joTag(root(body));
            if (!annotated(listed)) {
                return { act: 'done', found: joRead(listed) };
            }
            const request = this.#object(listed.id);
            this.#stage = { at: 'object', followed: 1, kept: joRead(listed) };
            return { act: 'send', request };
        }
        const reference = pointed(needed(members(root(body), ['object']), 'object'));
        if (reference.kind === COMMIT) {
            return { act: 'done', found: new Tag(this.#name, reference.sha, undefined, undefined) };
        }
        if (reference.kind !== TAG) {
            throw malformed();
        }
        const request = this.#object(reference.sha);
        this.#stage = { at: 'object', followed: 1, kept: undefined };
        return { act: 'send', request };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Tag | undefined> {
        return run(this, send);
    }

    /**
     * The request for the tag object `sha`.
     *
     * @throws {ForgeError} `malformed` where `sha` is not a full sha, which every tag object is
     *   named by
     */
    #object(sha: string): HttpRequest {
        if (!fullSha(sha)) {
            throw malformed();
        }
        return this.#repository.api().request('GET', `${this.#repository.url()}/git/tags/${sha}`);
    }

    /**
     * What follows the tag object `object`, the `followed`th, where `kept` holds what an earlier
     * one said.
     */
    #followed(object: TagObject, followed: number, kept: Tag | undefined): Step<Tag | undefined> {
        const tag = kept ?? new Tag(this.#name, '', worded(object.message), undefined);
        const created =
            object.date !== undefined && followed === 1 ? atAny(object.date) : tag.created();
        const dated = new Tag(tag.name(), tag.commit(), tag.message(), created);
        if (dated.commit() !== '') {
            return { act: 'done', found: dated };
        }
        const { kind, sha } = object.object;
        if (kind === COMMIT) {
            return { act: 'done', found: new Tag(dated.name(), sha, dated.message(), created) };
        }
        const most = this.#repository.api().readWithin().mostPages();
        if (kind !== TAG || followed >= most) {
            throw malformed();
        }
        const request = this.#object(sha);
        this.#stage = { at: 'object', followed: followed + 1, kept: dated };
        return { act: 'send', request };
    }
}

/**
 * `name`, a tag's, as the path of a URL, each of its names one segment.
 *
 * @throws {ForgeError} `bad_name` where it is empty, longer than is read, or holds a name that is
 *   empty, `.` or `..`
 */
function referencePath(name: string): string {
    segment(name);
    if (!name.split('/').every(isSegmentValue)) {
        throw new ForgeError('bad_name');
    }
    return pathSegments(name);
}

/**
 * The flow that lists `repository`'s tags.
 *
 * @internal
 */
export function tags(repository: Repository): Listing<Tag> {
    const forge = repository.forge();
    const size = repository.api().readWithin().pageOn(forge);
    const tail =
        forge === 'gitlab'
            ? `/repository/tags?per_page=${String(size)}`
            : `/tags?${sizedBy(forge)}=${String(size)}`;
    return new Listing(repository.api(), repository.url() + tail, page);
}

/**
 * The flow that reads `repository`'s tag `name`.
 *
 * @internal
 */
export function tag(repository: Repository, name: string): Tagging {
    const tail = {
        github: () => `/git/ref/tags/${referencePath(name)}`,
        gitlab: () => `/repository/tags/${segment(name)}`,
        forgejo: () => `/tags/${referencePath(name)}`,
    }[repository.forge()]();
    const first = repository.api().request('GET', repository.url() + tail);
    return new Tagging(repository, name, first);
}
