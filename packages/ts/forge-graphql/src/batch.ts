// The releases and tags of several repositories, asked of a forge's GraphQL API in one query.
//
// A poll of many repositories that asks each for its newest releases sends one request where REST
// sends one or more for each. GitHub names each repository by its path, under an alias, `m0` for
// the first, `m1` for the next, and answers `null` at the alias of one it has no such one of, or
// shows none of to the token, and lists an error at the alias of one it refuses, which leaves the
// others read; GitLab names each project by its id in one `projects(ids:)`
// connection, and leaves out one it shows none of. Forgejo has no GraphQL API.
//
// A batch asked in `light` fields reads enough of a release or a tag to tell it from those a poll
// read before, and in `full` all a release and a tag say, so a caller may ask a light batch of every
// repository and a full one of those that hold one it has not read.

import { lower } from '@nightworksio/lunarlight-shared';
import {
    type Api,
    type Flow,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    Release,
    type Send,
    type Step,
    Tag,
} from '@nightworksio/lunarlight-forge';
import { checked } from '@nightworksio/lunarlight-forge/family/answer';
import {
    GITLAB_PROJECT,
    data,
    globalNumber,
    graphqlRequest,
    targetOf,
    worded,
} from '@nightworksio/lunarlight-forge/family/graphql';
import {
    type Members,
    atAny,
    items,
    malformed,
    maybe,
    maybeFlag,
    maybeText,
    members,
    needFlag,
    needed,
    number,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import { run } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import {
    GRAPHQL_MOST_FIRST,
    GRAPHQL_MOST_NODES,
    Unresolved,
    type Variables,
    aliased,
    unique,
} from './query.ts';

/**
 * A repository a batch asks of: by its path, as GitHub's batch names one, or by its project id, as
 * GitLab's does.
 */
export type Member = { readonly path: string } | { readonly project: number };

/**
 * What a batch asks of each release and tag: `light`, a release's tag, its URL and whether it is a
 * draft or upcoming, and a tag's name, its commit and its object, enough to tell one from those a
 * poll read before; or `full`, all a release and a tag say, a release's name, notes and times
 * besides, and an annotated tag's message, its tagger's date and its commit's.
 */
export type Fields = 'light' | 'full';

/**
 * The repositories a batch asks of, as its forge names them: on GitHub each by its owner and name,
 * on GitLab each by its project id.
 */
type Asked =
    | { readonly named: readonly (readonly [string, string])[] }
    | { readonly projects: readonly number[] };

/** How many repositories `asked` names. */
function counted(asked: Asked): number {
    return 'named' in asked ? asked.named.length : asked.projects.length;
}

/** The fields of a release GitHub's light batch asks. */
const HUB_RELEASE_LIGHT = 'tagName url isDraft';
/** The fields of a release GitHub's full batch asks. */
const HUB_RELEASE_FULL = 'tagName name description url isDraft isPrerelease createdAt publishedAt';
/**
 * The fields of a tag GitHub's light batch asks: what it points at, and through an annotated tag's
 * object, the commit.
 */
const HUB_TAG_LIGHT = 'name target { __typename oid ... on Tag { target { __typename oid } } }';
/**
 * The fields of a tag GitHub's full batch asks: besides the light, an annotated tag's message and
 * its tagger's date, and when its commit was committed.
 */
const HUB_TAG_FULL =
    'name target { __typename oid ... on Commit { committedDate } ... on Tag { message tagger { date } target { __typename oid ... on Commit { committedDate } } } }';
/** The fields of a release GitLab's light batch asks. */
const LAB_RELEASE_LIGHT = 'tagName upcomingRelease links { selfUrl }';
/** The fields of a release GitLab's full batch asks. */
const LAB_RELEASE_FULL =
    'tagName name description createdAt releasedAt upcomingRelease links { selfUrl }';

/** What GitHub names an annotated tag's object by. */
const TAG = 'Tag';

/**
 * What a {@link Batch} found of one member: the repository, `undefined` where the forge has none such
 * or shows none to the token, or, on GitHub, the error it listed of that member alone, such as a
 * `FORBIDDEN` of an organization that lets the token in nowhere, beside which the others are read. A
 * member that was refused is not one that is gone, so a caller that drops what is gone keeps it.
 */
export type Found = Watched | Unresolved | undefined;

/** A repository a batch read: its id, its page, and its newest releases and tags. */
export class Watched {
    readonly #id: number;
    readonly #url: string | undefined;
    readonly #releases: readonly Release[];
    readonly #tags: readonly Tag[];

    /** @internal */
    constructor(
        id: number,
        url: string | undefined,
        releases: readonly Release[],
        tags: readonly Tag[],
    ) {
        this.#id = id;
        this.#url = url;
        this.#releases = releases;
        this.#tags = tags;
    }

    /** Its id: GitHub's database id, or GitLab's project id. */
    id(): number {
        return this.#id;
    }

    /** The URL of its page, where the forge names it. */
    url(): string | undefined {
        return this.#url;
    }

    /** Its newest releases, as many as the batch asked, newest first. */
    releases(): readonly Release[] {
        return this.#releases;
    }

    /**
     * Its newest tags, as many as the batch asked, by when the commit each points at was committed,
     * newest first.
     */
    tags(): readonly Tag[] {
        return this.#tags;
    }
}

/**
 * `count`, as a connection is asked for it.
 *
 * @throws {RangeError} where it is no whole number of none or more
 * @throws {ForgeError} `too_many` where it is more than {@link GRAPHQL_MOST_FIRST}
 */
function within(count: number): number {
    if (!Number.isSafeInteger(count) || count < 0) {
        throw new RangeError('a batch asks a whole number of none or more');
    }
    if (count > GRAPHQL_MOST_FIRST) {
        throw new ForgeError('too_many');
    }
    return count;
}

/**
 * The flow that asks several repositories for their newest releases and, on GitHub, tags, in one
 * query: what it finds is each member's, in the order of the members, or `undefined` where the
 * forge names no such one, or shows none to the token.
 */
export class Batch implements Flow<Found[]> {
    readonly #api: Api;
    readonly #members: Asked;
    readonly #releases: number;
    readonly #tags: number;
    readonly #fields: Fields;

    /** @internal */
    constructor(api: Api, members: Asked, releases: number, tags: number, fields: Fields) {
        this.#api = api;
        this.#members = members;
        this.#releases = releases;
        this.#tags = tags;
        this.#fields = fields;
    }

    /**
     * The batch asking each member for its newest `count` releases, none where it is none: GitHub's
     * by when each was made, GitLab's by when each was released.
     *
     * @throws {RangeError} where `count` is no whole number of none or more
     * @throws {ForgeError} `too_many` where `count` is more than one connection lists,
     *   {@link GRAPHQL_MOST_FIRST}, or the batch would ask GitHub for more nodes than it answers in
     *   one query, {@link GRAPHQL_MOST_NODES}
     */
    releases(count: number): Batch {
        const releases = within(count);
        return new Batch(this.#api, this.#members, releases, this.#tags, this.#fields).#weighed();
    }

    /**
     * The batch asking each member for its newest `count` tags, by when the commit each points at
     * was committed, none where it is none. A tag of a tag is not followed past the second: it is
     * found with that one as its target, which `Repository.completeTag` follows on.
     *
     * @throws {RangeError} where `count` is no whole number of none or more
     * @throws {ForgeError} `unsupported` on GitLab, whose GraphQL API lists no tags; `too_many` as
     *   {@link Batch.releases} says
     */
    tags(count: number): Batch {
        if (!('named' in this.#members)) {
            throw new ForgeError('unsupported');
        }
        const tags = within(count);
        return new Batch(this.#api, this.#members, this.#releases, tags, this.#fields).#weighed();
    }

    /** The batch asking each release and tag `fields`. */
    fields(fields: Fields): Batch {
        return new Batch(this.#api, this.#members, this.#releases, this.#tags, fields);
    }

    /** The batch, where GitHub answers the nodes it may answer in one query. */
    #weighed(): this {
        if (counted(this.#members) * (this.#releases + this.#tags + 1) > GRAPHQL_MOST_NODES) {
            throw new ForgeError('too_many');
        }
        return this;
    }

    /**
     * The query, which changes nothing, so its request may be sent again where it failed in a way
     * that may pass.
     */
    start(): HttpRequest {
        const asked = this.#members;
        const [query, variables] =
            'named' in asked ? this.#hubQuery(asked.named) : this.#labQuery(asked.projects);
        return graphqlRequest(this.#api, query, variables).with({ repeatable: true });
    }

    /**
     * @throws {ForgeError} as a GraphQL answer is refused, where it lists an error of none of the
     *   members or the rate limit's; `malformed` where it is no answer of the query, names an object's key
     *   more than once, leaves out a member's alias, or a time, a project's id or a repository's is
     *   not one
     */
    answer(response: HttpResponse): Step<Found[]> {
        unique(checked(this.#api.forge(), response));
        const asked = this.#members;
        const found =
            'named' in asked
                ? hubFound(asked.named.length, response)
                : labFound(asked.projects, response);
        return { act: 'done', found };
    }

    /** What the flow finds, its request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Found[]> {
        return run(this, send);
    }

    /**
     * The query GitHub is asked, and its variables: each member under its alias, its owner and name
     * the variables `o{i}` and `n{i}`.
     */
    #hubQuery(named: readonly (readonly [string, string])[]): [string, Variables] {
        const full = this.#fields === 'full';
        const release = full ? HUB_RELEASE_FULL : HUB_RELEASE_LIGHT;
        const tag = full ? HUB_TAG_FULL : HUB_TAG_LIGHT;
        const releases =
            this.#releases === 0
                ? ''
                : ` releases(first: ${String(this.#releases)}, orderBy: {field: CREATED_AT, direction: DESC}) { nodes { ${release} } }`;
        const tags =
            this.#tags === 0
                ? ''
                : ` refs(refPrefix: "refs/tags/", first: ${String(this.#tags)}, orderBy: {field: TAG_COMMIT_DATE, direction: DESC}) { nodes { ${tag} } }`;
        const declared: string[] = [];
        const fields: string[] = [];
        const variables: Record<string, string> = {};
        named.forEach(([owner, name], index) => {
            const i = String(index);
            declared.push(`$o${i}: String!, $n${i}: String!`);
            fields.push(
                ` m${i}: repository(owner: $o${i}, name: $n${i}) { databaseId url${releases}${tags} }`,
            );
            variables[`o${i}`] = owner;
            variables[`n${i}`] = name;
        });
        return [`query(${declared.join(', ')}) {${fields.join('')} }`, variables];
    }

    /** The query GitLab is asked, and its variables: the members' global ids. */
    #labQuery(projects: readonly number[]): [string, Variables] {
        const release = this.#fields === 'full' ? LAB_RELEASE_FULL : LAB_RELEASE_LIGHT;
        const releases =
            this.#releases === 0
                ? ''
                : ` releases(first: ${String(this.#releases)}, sort: RELEASED_AT_DESC) { nodes { ${release} } }`;
        const ids = projects.map((id) => `${GITLAB_PROJECT}${String(id)}`);
        const query = `query($ids: [ID!]) { projects(ids: $ids, first: ${String(ids.length)}) { nodes { id webUrl${releases} } } }`;
        return [query, { ids }];
    }
}

/**
 * What GitHub answered in `response` of a batch of `count` members: each at its alias, or the error
 * it lists of it.
 */
function hubFound(count: number, response: HttpResponse): Found[] {
    return aliased('github', response, count).map((answered) => {
        if (answered instanceof Unresolved) {
            return answered;
        }
        return answered.kind === 'null' ? undefined : hubRepository(members(answered));
    });
}

/** What GitLab answered in `response`: each of the projects `ids`, where it names it. */
function labFound(ids: readonly number[], response: HttpResponse): Found[] {
    const answered = data('gitlab', response, members);
    if (answered === undefined) {
        throw malformed();
    }
    const projects = new Map<number, Watched>();
    for (const node of nodesOf(members(needed(answered, 'projects')))) {
        const found = members(node);
        const id = globalNumber(text(found, 'id'), GITLAB_PROJECT);
        projects.set(id, labProject(id, found));
    }
    return ids.map((id) => projects.get(id));
}

/** The nodes of the connection `found` names, none where it names none. */
function nodesOf(found: Members | undefined): readonly Node[] {
    return found === undefined ? [] : items(needed(found, 'nodes'));
}

/** The connection `name` of `found`, where it names one that is not `null`. */
function connectionOf(found: Members, name: string): Members | undefined {
    const node = maybe(found, name);
    return node === undefined ? undefined : members(node);
}

/** A repository, as GitHub's batch answers it. */
function hubRepository(found: Members): Watched {
    const id = number(found, 'databaseId');
    return new Watched(
        id,
        maybeText(found, 'url'),
        nodesOf(connectionOf(found, 'releases')).map((node) => hubRelease(members(node))),
        nodesOf(connectionOf(found, 'refs')).flatMap((node) => hubRef(members(node))),
    );
}

/** A release, as GitHub's batch answers it: what a light batch does not ask is not there. */
function hubRelease(found: Members): Release {
    return Release.of({
        tag: text(found, 'tagName'),
        name: maybeText(found, 'name'),
        body: maybeText(found, 'description'),
        draft: needFlag(found, 'isDraft'),
        prerelease: maybeFlag(found, 'isPrerelease'),
        upcoming: undefined,
        url: text(found, 'url'),
        created: atAny(maybeText(found, 'createdAt')),
        published: atAny(maybeText(found, 'publishedAt')),
    });
}

/** What a tag points at, as GitHub names it. */
interface Pointed {
    readonly kind: string;
    readonly oid: string;
    readonly found: Members;
}

/** What `node`, a tag's or a tag object's `target`, points at, where it is not `null`. */
function pointed(found: Members): Pointed | undefined {
    const node = maybe(found, 'target');
    if (node === undefined) {
        return undefined;
    }
    const target = members(node);
    return { kind: text(target, '__typename'), oid: text(target, 'oid'), found: target };
}

/**
 * The tag GitHub's GraphQL API answers as `found`, or none where GitHub names nothing it points at.
 *
 * @internal
 */
export function hubRef(found: Members): Tag[] {
    const first = pointed(found);
    const object = first?.kind === TAG ? first : undefined;
    const last = object === undefined ? first : pointed(object.found);
    const target = last === undefined ? undefined : targetOf(lower(last.kind), last.oid);
    if (last === undefined || target === undefined) {
        return [];
    }
    const tagger = object === undefined ? undefined : maybe(object.found, 'tagger');
    const tagged = tagger === undefined ? undefined : members(tagger);
    const created = atAny(tagged === undefined ? undefined : maybeText(tagged, 'date'));
    return [
        new Tag({
            name: text(found, 'name'),
            target,
            message: worded(object === undefined ? undefined : maybeText(object.found, 'message')),
            created,
            committed: atAny(maybeText(last.found, 'committedDate')),
            object: object?.oid,
        }),
    ];
}

/** A project, as GitLab's batch answers it. */
function labProject(id: number, found: Members): Watched {
    const releases = nodesOf(connectionOf(found, 'releases')).map((node) => {
        const release = members(node);
        return Release.of({
            tag: text(release, 'tagName'),
            name: maybeText(release, 'name'),
            body: maybeText(release, 'description'),
            draft: false,
            prerelease: undefined,
            upcoming: maybeFlag(release, 'upcomingRelease'),
            url: text(members(needed(release, 'links')), 'selfUrl'),
            created: atAny(maybeText(release, 'createdAt')),
            published: atAny(maybeText(release, 'releasedAt')),
        });
    });
    return new Watched(id, maybeText(found, 'webUrl'), releases, []);
}

/**
 * The batch that asks `members` of `api` for their newest releases and tags, which asks neither
 * until `Batch.releases` and `Batch.tags` say how many, each in `light` fields until `Batch.fields`
 * says otherwise.
 *
 * @throws {ForgeError} `unsupported` on Forgejo, which has no GraphQL API, and where a member is
 *   not named as the forge's batch names one: by its path on GitHub and by its project id on
 *   GitLab; `bad_repository` where a path is not a repository's; `bad_name` where a project id is
 *   no whole number of one or more, or is larger than `MOST_NUMBER`; `empty` where there are no
 *   members; and `too_many` where there are more than GitLab lists of one connection,
 *   {@link GRAPHQL_MOST_FIRST}, or more than GitHub answers nodes in one query,
 *   {@link GRAPHQL_MOST_NODES}
 */
export function batch(api: Api, asked: readonly Member[]): Batch {
    const forge = api.forge();
    if (forge === 'forgejo') {
        throw new ForgeError('unsupported');
    }
    const members: Asked =
        forge === 'github'
            ? { named: asked.map((one) => named(api, one)) }
            : { projects: asked.map(project) };
    const count = counted(members);
    if (count === 0) {
        throw new ForgeError('empty');
    }
    if (count > (forge === 'gitlab' ? GRAPHQL_MOST_FIRST : GRAPHQL_MOST_NODES)) {
        throw new ForgeError('too_many');
    }
    return new Batch(api, members, 0, 0, 'light');
}

/**
 * `member`'s owner and name, as GitHub's batch names one.
 *
 * @throws {ForgeError} `unsupported` where it is a project id, and `bad_repository` where its path
 *   is not a repository's
 */
function named(api: Api, member: Member): readonly [string, string] {
    if (!('path' in member)) {
        throw new ForgeError('unsupported');
    }
    const { path } = member;
    api.repository(path);
    const slash = path.indexOf('/');
    return [path.slice(0, slash), path.slice(slash + 1)];
}

/**
 * `member`'s project id, as GitLab's batch names one.
 *
 * @throws {ForgeError} `unsupported` where it is a path, and `bad_name` where its id is no whole
 *   number of one or more, or is larger than `MOST_NUMBER`
 */
function project(member: Member): number {
    if (!('project' in member)) {
        throw new ForgeError('unsupported');
    }
    const id = member.project;
    // A safe integer is no larger than `MOST_NUMBER`, the most a number holds exactly.
    if (!Number.isSafeInteger(id) || id < 1) {
        throw new ForgeError('bad_name');
    }
    return id;
}
