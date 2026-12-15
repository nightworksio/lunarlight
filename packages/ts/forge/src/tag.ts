// A repository's tags: listed, and read one at a time with what an annotated tag says of itself.
//
// A poll reads tags back weighed by their names alone: a tag is a name for a commit, and the time
// it was made, or its commit committed, says nothing of when it was pushed, as an old commit is
// tagged today. GitLab is asked for the tags last changed first and Forgejo lists the newest
// first, so a read stops at a page that holds a name the poll before read; GitHub lists them by
// name, in no order a read can stop at, so its listing is read whole at every poll, with no
// validators.

import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    Stamped,
    type Step,
    isSegmentValue,
    run,
} from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import type { Page, Weighed } from './account.ts';
import { checked } from './answer.ts';
import { fullSha } from './branch.ts';
import { ForgeError } from './error.ts';
import { pathSegments } from './files.ts';
import { type Forge, sizedBy } from './forge.ts';
import { Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import { blank, segment } from './names.ts';
import {
    type Members,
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

/** What a tag is made of, as the forge said it. */
interface Said {
    readonly name: string;
    readonly commit: string;
    readonly message?: string | undefined;
    readonly created?: Moment | undefined;
    readonly committed?: Moment | undefined;
    readonly object?: string | undefined;
}

/** A tag, as any of the forges describes it. */
export class Tag {
    readonly #said: Said;

    /** @internal */
    constructor(said: Said) {
        this.#said = said;
    }

    /** Its name. */
    name(): string {
        return this.#said.name;
    }

    /** The sha of the commit it points at, through any tag object between. */
    commit(): string {
        return this.#said.commit;
    }

    /**
     * What an annotated tag says, where it says more than white space: a lightweight tag says
     * nothing, and GitHub's listing names no tag's message.
     */
    message(): string | undefined {
        return this.#said.message;
    }

    /**
     * When an annotated tag was made, where the forge says: GitLab's `created_at`, and the date of
     * its tagger where it is read one at a time from GitHub or Forgejo. A lightweight tag is a name
     * for a commit, made at no time of its own.
     */
    created(): Moment | undefined {
        return this.#said.created;
    }

    /**
     * When the commit it points at was committed, where the forge says: GitLab and Forgejo name it
     * in a listing and where one tag is read, and GitHub where a lightweight tag is read one at a
     * time, its commit read for it. A tag pushed today may point at a commit of long ago.
     */
    committed(): Moment | undefined {
        return this.#said.committed;
    }

    /**
     * The sha of an annotated tag's object, the first where one points at another, where the forge
     * names it: GitLab's `target` and Forgejo's `id`, and GitHub's reference where one tag is read.
     * A lightweight tag has none, and GitHub's listing names none.
     */
    object(): string | undefined {
        return this.#said.object;
    }

    /**
     * What it is made of, for a tag made from it.
     *
     * @internal
     */
    said(): Said {
        return this.#said;
    }
}

/**
 * `message`, where it holds more than white space.
 *
 * @internal
 */
export function worded(message: string | undefined): string | undefined {
    return message === undefined || blank(message) ? undefined : message;
}

/** The sha of the commit a tag of GitHub and Forgejo names as `commit`. */
function hubCommit(found: Members): string {
    return text(members(needed(found, 'commit')), 'sha');
}

/** A tag, as GitHub lists it. */
function hubTag(node: Node): Tag {
    const found = members(node);
    return new Tag({ name: text(found, 'name'), commit: hubCommit(found) });
}

/**
 * A tag, as Forgejo describes it: its `id` is its tag object's, or the commit's for a lightweight
 * tag, and its commit says when it was committed.
 */
interface JoTag {
    readonly name: string;
    readonly message: string | undefined;
    readonly id: string;
    readonly commit: string;
    readonly committed: Moment | undefined;
}

/** The tag Forgejo describes as `node`. */
function joTag(node: Node): JoTag {
    const found = members(node);
    const commit = members(needed(found, 'commit'));
    return {
        name: text(found, 'name'),
        message: maybeText(found, 'message'),
        id: text(found, 'id'),
        commit: text(commit, 'sha'),
        committed: atAny(maybeText(commit, 'created')),
    };
}

/** Whether Forgejo's `tag` is annotated: its id is a tag object's, not its commit's. */
function annotated(tag: JoTag): boolean {
    return tag.id !== tag.commit;
}

/** The tag Forgejo's `tag` is. */
function joRead(tag: JoTag): Tag {
    const object = annotated(tag) ? tag.id : undefined;
    return new Tag({
        name: tag.name,
        commit: tag.commit,
        // Forgejo writes a lightweight tag's commit's message as its own.
        message: object === undefined ? undefined : worded(tag.message),
        committed: tag.committed,
        object,
    });
}

/**
 * A tag, as GitLab describes it: its `target` is its tag object's, or the commit's for a
 * lightweight tag, and its commit says when it was committed.
 */
function labTag(node: Node): Tag {
    const found = members(node);
    const message = maybeText(found, 'message');
    const created = maybeText(found, 'created_at');
    const target = maybeText(found, 'target');
    const commit = members(needed(found, 'commit'));
    const id = text(commit, 'id');
    return new Tag({
        name: text(found, 'name'),
        commit: id,
        message: worded(message),
        created: atAny(created),
        committed: atAny(maybeText(commit, 'committed_date')),
        object: target === id ? undefined : target,
    });
}

/** When the commit GitHub's Git data describes in `body` was committed, where it says. */
function committedIn(body: string): Moment | undefined {
    const committer = maybe(members(root(body)), 'committer');
    return committer === undefined ? undefined : atAny(maybeText(members(committer), 'date'));
}

/** What a reference or a tag object points at, as GitHub and Forgejo name it. */
interface Pointed {
    readonly kind: string;
    readonly sha: string;
}

/** What `node`, a reference's or a tag object's `object`, points at. */
function pointed(node: Node): Pointed {
    const found = members(node);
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
    const found = members(root(body));
    const message = maybeText(found, 'message');
    const tagger = maybe(found, 'tagger');
    const date = tagger === undefined ? undefined : maybeText(members(tagger), 'date');
    return { message, date, object: pointed(needed(found, 'object')) };
}

/** What a commit is named in a reference and a tag object. */
const COMMIT = 'commit';

/** What a tag object is named in a reference and a tag object. */
const TAG = 'tag';

/** The tags one page of `forge`'s lists. */
function listed(forge: Forge, body: string): Tag[] {
    const read = { github: hubTag, gitlab: labTag, forgejo: (node: Node) => joRead(joTag(node)) };
    return items(root(body)).map(read[forge]);
}

/** The tags one page of `forge`'s lists, each weighed by its name. */
function weigh(forge: Forge, body: string): Weighed<Tag>[] {
    return listed(forge, body).map((tag) => [new Stamped(tag.name(), undefined), tag]);
}

/** The tags one page of `forge`'s lists, and how many. */
function page(forge: Forge, body: string): Page<Tag> {
    const read = listed(forge, body);
    return [read, read.length];
}

/**
 * Where a {@link Tagging} stands: the tag, or on GitHub its reference, is read; or a tag object
 * is, the `followed`th, the tag's message and date kept from the first, the first's sha, and on
 * Forgejo the commit it points at, which its listing names; or on GitHub the commit a lightweight
 * tag points at, for when it was committed.
 */
type Stage =
    | { readonly at: 'named' }
    | { readonly at: 'object'; readonly followed: number; readonly kept: Tag }
    | { readonly at: 'commit'; readonly kept: Tag };

/** Where a {@link Tagging} stands before its first answer. */
const NAMED: Stage = { at: 'named' };

/**
 * The flow that reads one tag: it, or nothing where there is none.
 *
 * GitHub names a tag by its reference alone, which points at a commit for a lightweight tag, read
 * from its Git data for when it was committed, or at a tag object for an annotated one, whose
 * message and date are read from it, followed to the commit it points at. Forgejo names the
 * commit, and its tag object is read for its date.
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
        if (stage.at === 'commit') {
            const committed = committedIn(body);
            return { act: 'done', found: new Tag({ ...stage.kept.said(), committed }) };
        }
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
        const reference = pointed(needed(members(root(body)), 'object'));
        if (reference.kind === COMMIT) {
            const request = this.#git('commits', reference.sha);
            this.#stage = {
                at: 'commit',
                kept: new Tag({ name: this.#name, commit: reference.sha }),
            };
            return { act: 'send', request };
        }
        if (reference.kind !== TAG) {
            throw malformed();
        }
        const request = this.#object(reference.sha);
        const kept = new Tag({ name: this.#name, commit: '', object: reference.sha });
        this.#stage = { at: 'object', followed: 1, kept };
        return { act: 'send', request };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Tag | undefined> {
        return run(this, send);
    }

    /** The request for the tag object `sha`, as {@link Tagging.#git} asks it. */
    #object(sha: string): HttpRequest {
        return this.#git('tags', sha);
    }

    /**
     * The request for the Git object `sha` of the kind `kind`, as GitHub's Git data API names one.
     *
     * @throws {ForgeError} `malformed` where `sha` is not a full sha, which every Git object is
     *   named by
     */
    #git(kind: 'tags' | 'commits', sha: string): HttpRequest {
        if (!fullSha(sha)) {
            throw malformed();
        }
        return this.#repository
            .api()
            .request('GET', `${this.#repository.url()}/git/${kind}/${sha}`);
    }

    /**
     * What follows the tag object `object`, the `followed`th, where `kept` holds what the listing or
     * an earlier object said: the first's message, where nothing before said one, and its tagger's
     * date.
     */
    #followed(object: TagObject, followed: number, kept: Tag): Step<Tag | undefined> {
        const first = followed === 1;
        const message = kept.message() ?? (first ? worded(object.message) : undefined);
        // The first tag object dates the tag: what is kept before it is dated by nothing.
        const created = first ? atAny(object.date) : kept.created();
        const dated = new Tag({ ...kept.said(), message, created });
        if (dated.commit() !== '') {
            return { act: 'done', found: dated };
        }
        const { kind, sha } = object.object;
        if (kind === COMMIT) {
            return { act: 'done', found: new Tag({ ...dated.said(), commit: sha }) };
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
    return new Listing(repository.api(), repository.url() + tail, page, {
        weigh,
        byChange: forge === 'gitlab' ? 'order_by=updated&sort=desc' : undefined,
        byMade: forge === 'github',
        untimed: true,
    });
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
