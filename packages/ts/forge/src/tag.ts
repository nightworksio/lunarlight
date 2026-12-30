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
import { checked, saidIn } from './answer.ts';
import { fullSha } from './branch.ts';
import { ForgeError } from './error.ts';
import { pathSegments } from './files.ts';
import { type Forge, sizedBy } from './forge.ts';
import { Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import { blank, segment } from './names.ts';
import { atAny, items, malformed, maybe, maybeText, members, needed, root, text } from './read.ts';
import type { Repository } from './repository.ts';

/**
 * What an object of git's is that is no commit: what a file holds, a directory, or an annotated
 * tag's object, which was not followed to what it points at.
 */
export type ObjectKind = 'blob' | 'tree' | 'tag';

/**
 * What a tag points at, through each tag object between that was read, by its sha. Nearly every tag
 * points at a commit, and git lets one point at any object.
 *
 * It is `unsaid` where the forge does not say what it is: a listing of Forgejo names what an
 * annotated tag points at and not its kind. `Repository.completeTag` asks whether it is a commit.
 */
export interface TagTarget {
    readonly kind: 'commit' | ObjectKind | 'unsaid';
    readonly id: string;
}

/** What a tag is made of, as the forge said it. */
interface Said {
    readonly name: string;
    readonly target: TagTarget;
    readonly message?: string | undefined;
    readonly created?: Moment | undefined;
    readonly committed?: Moment | undefined;
    readonly object?: string | undefined;
    readonly unconfirmed?: boolean | undefined;
}

/** A tag, as any of the forges describes it. */
export class Tag {
    readonly #said: Said;

    /** Made by forge and the packages of its families, of what a forge answered. */
    constructor(said: Said) {
        this.#said = said;
    }

    /** Its name. */
    name(): string {
        return this.#said.name;
    }

    /** What it points at, through each tag object between that was read. */
    target(): TagTarget {
        return this.#said.target;
    }

    /**
     * The sha of the commit it points at, where the forge says that it is one, as
     * {@link Tag.target} says of any object.
     *
     * An annotated tag that Forgejo lists has none: its listing does not say what such a tag points
     * at, which `Repository.completeTag` asks. One of GitLab's is GitLab's word, as
     * {@link Tag.unconfirmed} says.
     */
    commit(): string | undefined {
        const { kind, id } = this.#said.target;
        return kind === 'commit' ? id : undefined;
    }

    /**
     * Whether its commit is the forge's word alone, which may be wrong: so it is of an annotated tag
     * of GitLab's.
     *
     * GitLab names the last commit of the default branch as the commit of a tag that reaches none,
     * one of a blob or a tree, and its answer tells such a tag from one of that commit by nothing.
     * Whoever builds or releases from the commit asks first, by `Repository.confirmTag`.
     */
    unconfirmed(): boolean {
        return this.#said.unconfirmed === true;
    }

    /**
     * What an annotated tag says, where it says more than white space: a lightweight tag says
     * nothing, and GitHub's listing names no tag's message.
     */
    message(): string | undefined {
        return this.#said.message;
    }

    /**
     * When an annotated tag was made, where the forge says: GitLab's `created_at`, the date of its
     * tagger in Forgejo's listing, and GitHub's where it is read one at a time. A lightweight tag is
     * a name for a commit, made at no time of its own.
     */
    created(): Moment | undefined {
        return this.#said.created;
    }

    /**
     * When the commit it points at was committed, where the forge says: GitLab names it in a listing
     * and where one tag is read, Forgejo of a lightweight tag alone, and GitHub where a lightweight
     * tag is read one at a time, its commit read for it. A tag pushed today may point at a commit of
     * long ago.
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

/** `message`, where it holds more than white space. */
export function worded(message: string | undefined): string | undefined {
    return message === undefined || blank(message) ? undefined : message;
}

/** A tag, as GitHub lists it. */
function hubTag(node: Node): Tag {
    const found = members(node);
    const id = text(members(needed(found, 'commit')), 'sha');
    return new Tag({ name: text(found, 'name'), target: { kind: 'commit', id } });
}

/**
 * A tag, as Forgejo describes it: its `id` is its tag object's, or the commit's for a lightweight
 * tag. What it points at is always named as a commit, whatever it is, and made when a lightweight
 * tag's commit was committed, or an annotated tag was tagged.
 */
function joTag(node: Node): Tag {
    const found = members(node);
    const name = text(found, 'name');
    const message = maybeText(found, 'message');
    const object = text(found, 'id');
    const commit = members(needed(found, 'commit'));
    const id = text(commit, 'sha');
    const at = atAny(maybeText(commit, 'created'));
    return object === id
        ? // Forgejo writes a lightweight tag's commit's message as its own.
          new Tag({ name, target: { kind: 'commit', id }, committed: at })
        : new Tag({
              name,
              target: { kind: 'unsaid', id },
              message: worded(message),
              created: at,
              object,
          });
}

/**
 * A tag, as GitLab describes it: its `target` is its tag object's, or what a lightweight tag points
 * at, which is its commit, and its commit says when it was committed.
 *
 * Where a tag reaches no commit, GitLab names the last commit of the default branch as its commit,
 * or none in a repository without one. A lightweight tag of that kind is told by its `target`,
 * which is another than the commit's while nobody tagged it. An annotated one is not, so its
 * commit is unconfirmed.
 */
function labTag(node: Node): Tag {
    const found = members(node);
    const name = text(found, 'name');
    const message = worded(maybeText(found, 'message'));
    const created = atAny(maybeText(found, 'created_at'));
    const named = maybe(found, 'commit');
    const commit = named === undefined ? undefined : members(named);
    const id = commit === undefined ? undefined : text(commit, 'id');
    const target = maybeText(found, 'target');
    const object = target === id ? undefined : target;
    const tagged = message !== undefined || created !== undefined;
    if (commit !== undefined && id !== undefined && (tagged || object === undefined)) {
        const committed = atAny(maybeText(commit, 'committed_date'));
        return new Tag({
            name,
            target: { kind: 'commit', id },
            message,
            created,
            committed,
            object,
            unconfirmed: object !== undefined,
        });
    }
    if (object === undefined) {
        throw malformed();
    }
    return tagged
        ? new Tag({ name, target: { kind: 'tag', id: object }, message, created, object })
        : new Tag({ name, target: { kind: 'unsaid', id: object } });
}

/** When the commit GitHub's Git data describes in `body` was committed, where it says. */
function committedIn(body: string): Moment | undefined {
    const committer = maybe(members(root(body)), 'committer');
    return committer === undefined ? undefined : atAny(maybeText(members(committer), 'date'));
}

/** What git names each kind of object, as a reference and a tag object do. */
const KINDS = ['commit', 'blob', 'tree', 'tag'] as const;

/** The object `id` of the kind git writes as `kind`, or nothing where it has no such kind. */
export function targetOf(kind: string, id: string): TagTarget | undefined {
    const known = KINDS.find((one) => one === kind);
    return known === undefined ? undefined : { kind: known, id };
}

/**
 * What `node`, a reference's or a tag object's `object`, points at.
 *
 * @throws {ForgeError} `malformed` where git has no such kind of object
 */
function pointed(node: Node): TagTarget {
    const found = members(node);
    const target = targetOf(text(found, 'type'), text(found, 'sha'));
    if (target === undefined) {
        throw malformed();
    }
    return target;
}

/** An annotated tag's object, as GitHub and Forgejo describe it. */
interface TagObject {
    readonly message: string | undefined;
    readonly date: string | undefined;
    readonly target: TagTarget;
}

/** The tag object `body` describes. */
function tagObject(body: string): TagObject {
    const found = members(root(body));
    const message = maybeText(found, 'message');
    const tagger = maybe(found, 'tagger');
    const date = tagger === undefined ? undefined : maybeText(members(tagger), 'date');
    return { message, date, target: pointed(needed(found, 'object')) };
}

/** The tags one page of `forge`'s lists. */
function listed(forge: Forge, body: string): Tag[] {
    const read = { github: hubTag, gitlab: labTag, forgejo: joTag };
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
 * is, the `followed`th, the tag kept as the listing and the objects before it said, its message and
 * date the first's; or on GitHub the commit a lightweight tag points at, for when it was committed;
 * or on GitLab the commit an annotated tag's object reaches.
 */
type Stage =
    | { readonly at: 'named' }
    | { readonly at: 'object'; readonly followed: number; readonly kept: Tag }
    | { readonly at: 'commit' | 'confirm'; readonly kept: Tag };

/** Where a {@link Tagging} stands before its first answer. */
const NAMED: Stage = { at: 'named' };

/**
 * What GitLab says of a commit that is not there, beside a `404`, which it answers of a project it
 * does not show too.
 */
const NO_COMMIT = '404 Commit Not Found';

/**
 * `tag` with the commit `response` says its object reaches, or, where it reaches none, with that
 * object as its target, as GitLab does not say what the object points at.
 */
function confirmed(response: HttpResponse, tag: Tag): Tag {
    const said = { ...tag.said(), unconfirmed: false };
    const object = tag.object();
    if (object !== undefined && response.status === 404 && saidIn(response) === NO_COMMIT) {
        return new Tag({ ...said, target: { kind: 'tag', id: object }, committed: undefined });
    }
    const found = members(root(checked('gitlab', response)));
    const committed = atAny(maybeText(found, 'committed_date'));
    return new Tag({ ...said, target: { kind: 'commit', id: text(found, 'id') }, committed });
}

/**
 * The request for the Git object `sha` of `repository`, of the kind `kind`, as GitHub's Git data API
 * names one.
 *
 * @throws {ForgeError} `malformed` where `sha` is not a full sha, which every Git object is named by
 */
function git(repository: Repository, kind: 'tags' | 'commits', sha: string): HttpRequest {
    if (!fullSha(sha)) {
        throw malformed();
    }
    return repository.api().request('GET', `${repository.url()}/git/${kind}/${sha}`);
}

/**
 * The flow that reads one tag: it, or nothing where there is none.
 *
 * GitHub names a tag by its reference alone, which points at a commit for a lightweight tag, read
 * from its Git data for when it was committed, or at a tag object for an annotated one, whose
 * message and date are read from it, followed to what it points at. Forgejo names what an annotated
 * tag points at and not whether it is a commit, for which its tag object is read.
 *
 * A tag of a blob or a tree is found with it as its {@link Tag.target}. So is one of a tag object
 * past as many as the most pages of a listing, which `Repository.completeTag` follows on.
 */
export class Tagging implements Flow<Tag | undefined> {
    readonly #repository: Repository;
    readonly #name: string;
    readonly #first: HttpRequest;
    /** Where it stands at the answer to its first request. */
    readonly #begins: Stage;
    #stage: Stage;

    /** @internal */
    constructor(repository: Repository, name: string, first: HttpRequest, begins: Stage = NAMED) {
        this.#repository = repository;
        this.#name = name;
        this.#first = first;
        this.#begins = begins;
        this.#stage = begins;
    }

    start(): HttpRequest {
        this.#stage = this.#begins;
        return this.#first;
    }

    /**
     * @throws {ForgeError} where the forge refuses, or answers what is too long or not the tag;
     *   and `malformed` where a reference or a tag object points at what git has no such kind of, or
     *   names a commit or a tag object to read by what is no full sha
     */
    answer(response: HttpResponse): Step<Tag | undefined> {
        const forge = this.#repository.forge();
        const stage = this.#stage;
        this.#stage = NAMED;
        if (stage.at === 'named' && response.status === 404) {
            return { act: 'done', found: undefined };
        }
        if (stage.at === 'object' && forge === 'forgejo' && response.status === 400) {
            // Forgejo follows the object to its commit itself, and answers so where there is none.
            return { act: 'done', found: stage.kept };
        }
        if (stage.at === 'confirm') {
            return { act: 'done', found: confirmed(response, stage.kept) };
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
            const tag = joTag(root(body));
            const object = tag.object();
            return object === undefined
                ? { act: 'done', found: tag }
                : this.#follow(object, 1, tag);
        }
        const target = pointed(needed(members(root(body)), 'object'));
        const said = { name: this.#name, target };
        if (target.kind === 'tag') {
            return this.#follow(target.id, 1, new Tag({ ...said, object: target.id }));
        }
        const kept = new Tag(said);
        if (target.kind !== 'commit') {
            return { act: 'done', found: kept };
        }
        const request = git(this.#repository, 'commits', target.id);
        this.#stage = { at: 'commit', kept };
        return { act: 'send', request };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Tag | undefined> {
        return run(this, send);
    }

    /** The tag object `sha`, the `followed`th, asked for, the tag kept as `kept`. */
    #follow(sha: string, followed: number, kept: Tag): Step<Tag | undefined> {
        const request = git(this.#repository, 'tags', sha);
        this.#stage = { at: 'object', followed, kept };
        return { act: 'send', request };
    }

    /**
     * What follows the tag object `object`, the `followed`th, where `kept` holds what the listing or
     * an earlier object said: the first's message, where nothing before said one, and its tagger's
     * date.
     */
    #followed(object: TagObject, followed: number, kept: Tag): Step<Tag | undefined> {
        const first = followed === 1;
        const message = kept.message() ?? (first ? worded(object.message) : undefined);
        const dated = first ? atAny(object.date) : undefined;
        const created = dated ?? kept.created();
        const { target } = object;
        const tag = new Tag({ ...kept.said(), target, message, created });
        const most = this.#repository.api().readWithin().mostPages();
        return target.kind === 'tag' && followed < most
            ? this.#follow(target.id, followed + 1, tag)
            : { act: 'done', found: tag };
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

/**
 * The flow that reads of `tag` what it does not say and `repository`'s forge does, or nothing where
 * there is nothing more to ask.
 *
 * @internal
 */
export function completeTag(repository: Repository, named: Tag): Tagging | undefined {
    const forge = repository.forge();
    const object = named.object();
    const dated = named.created() !== undefined;
    const { kind, id } = named.target();
    if (object === undefined) {
        const bare = kind === 'commit' && named.committed() === undefined;
        return forge === 'github' && bare ? tag(repository, named.name()) : undefined;
    }
    const onward = kind === 'tag' && dated;
    if (forge === 'gitlab' || (dated && !onward && kind !== 'unsaid')) {
        return undefined;
    }
    const first = git(repository, 'tags', onward ? id : object);
    const begins: Stage = { at: 'object', followed: onward ? 2 : 1, kept: named };
    return new Tagging(repository, named.name(), first, begins);
}

/**
 * The flow that asks GitLab whether `named` reaches the commit it names, or nothing where the commit
 * is no forge's word alone.
 *
 * @internal
 */
export function confirmTag(repository: Repository, named: Tag): Tagging | undefined {
    const object = named.object();
    if (object === undefined || !named.unconfirmed()) {
        return undefined;
    }
    if (!fullSha(object)) {
        throw malformed();
    }
    const url = `${repository.url()}/repository/commits/${object}`;
    const first = repository.api().request('GET', url);
    return new Tagging(repository, named.name(), first, { at: 'confirm', kept: named });
}
