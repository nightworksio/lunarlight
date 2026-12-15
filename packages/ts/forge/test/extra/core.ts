// The calls of the core past those `answer.ts` and `rest.ts` name, and the `host/…` cases, as
// `crates/lunarlight-forge/tests/vectors/core.rs` writes them: listings that stop at a link outside
// the API, asked again by their validators, or counted; reads that keep their answer's date; queries
// and connections a caller writes for a forge's GraphQL API, several repositories' releases and tags
// in one query; tags read to their commits; and a forge's host read into its API. And the answer a
// case names, read within the bytes it names, as every kind of case reads one.

import { type Json, JsonNumber, JsonObject } from '@nightworksio/lunarlight-json';

import { type Fields, fields, list, number, text } from '../../../tools/vectors.ts';
import {
    type Answered,
    type Batch,
    type Commit,
    type Member,
    type Watched,
    type Dated,
    type Dating,
    type Flow,
    type Get,
    type Unresolved,
    type HttpResponse,
    type Issue,
    type Listed,
    type Listing,
    type Milestone,
    type PullRequest,
    type Release,
    type Relisted,
    type Relisting,
    type Repository,
    type Tag,
    type Variables,
    Validators,
    apiOf,
    forgeNamed,
    forgeOf,
    isServer,
} from '../../src/index.ts';
import type { Calls } from '../calls.ts';
import { time } from '../item.ts';
import { restWritten } from '../rest.ts';

/** What a relisting found, with how each of its items is written. */
class Written<T> {
    readonly found: Relisted<T> | undefined;
    readonly key: (item: T) => unknown;

    constructor(found: Relisted<T> | undefined, key: (item: T) => unknown) {
        this.found = found;
        this.key = key;
    }

    /** What it found, as a `relisted` call writes it. */
    written(): unknown {
        const { found } = this;
        if (found === undefined) {
            return null;
        }
        if (found === 'unchanged') {
            return found;
        }
        return {
            found: found.listed.items().map(this.key),
            whole: found.listed.whole(),
            validators: found.validators.map((one) => ({
                etag: one.etag ?? null,
                last_modified: one.lastModified ?? null,
            })),
        };
    }
}

/**
 * A listing asked again by its validators, what it finds written as a `relisted` call writes it,
 * each item by `key`: for a family whose listings are asked so too.
 */
export function relisted<T>(relisting: Relisting<T>, key: (item: T) => unknown): Flow<unknown> {
    return {
        start: () => relisting.start(),
        answer: (response) => {
            const step = relisting.answer(response);
            return step.act === 'done'
                ? { act: 'done', found: new Written(step.found, key) }
                : step;
        },
    };
}

/** A flow whose found is written by `write`. */
class Writing {
    readonly write: () => unknown;

    constructor(write: () => unknown) {
        this.write = write;
    }
}

/** `flow`, what it finds written by `write`: for a family that writes what a call finds its own way. */
export function writing<F>(flow: Flow<F>, write: (found: F) => unknown): Flow<unknown> {
    return {
        start: () => flow.start(),
        answer: (response) => {
            const step = flow.answer(response);
            return step.act === 'done'
                ? { act: 'done', found: new Writing(() => write(step.found)) }
                : step;
        },
    };
}

/**
 * A read that keeps its answer's `Date`, what it finds written as a `dated` call writes it, the
 * item by `key`: for a family whose reads are dated too.
 */
export function dated<T>(dating: Dating<T>, key: (item: T) => unknown): Flow<unknown> {
    return writing(dating, (found: Dated<T> | undefined) =>
        found === undefined ? null : { item: key(found.item), date: time(found.date()) },
    );
}

/** The read `value` names, keeping its answer's `Date`. */
function date(asked: Repository, value: unknown): Flow<unknown> {
    const [[name, read] = []] = Object.entries(
        fields(value, ['issue', 'pull', 'commit', 'release']),
    );
    const dating = <T>(get: Get<T>, key: (item: T) => unknown): Flow<unknown> =>
        dated(get.dated(), key);
    switch (name) {
        case 'issue':
            return dating(asked.issue(number(read)), (one: Issue) => one.number());
        case 'pull':
            return dating(asked.pull(number(read)), (one: PullRequest) => one.number());
        case 'commit':
            return dating(asked.commit(text(read)), (one: Commit) => one.sha());
        case 'release':
            return dating(asked.release(text(read)), (one: Release) => one.tag());
        default:
            throw new TypeError('no read is dated so');
    }
}

/**
 * A listing, what it finds written as a `counted` call writes it, each item by `key`: for a family
 * whose listings say how many they hold.
 */
export function counted<T>(listing: Listing<T>, key: (item: T) => unknown): Flow<unknown> {
    return writing(listing, (found: Listed<T> | undefined) =>
        found === undefined
            ? null
            : { found: found.items().map(key), whole: found.whole(), total: found.total() ?? null },
    );
}

/** The listing `of` names, with how many the forge says it holds. */
function count(asked: Repository, value: unknown): Flow<unknown> {
    const of = text(fields(value, ['of'])['of']);
    switch (of) {
        case 'issues':
            return counted(asked.issues('all'), (one: Issue) => one.number());
        case 'pulls':
            return counted(asked.pulls('all'), (one: PullRequest) => one.number());
        case 'releases':
            return counted(asked.releases(), (one: Release) => one.tag());
        case 'tags':
            return counted(asked.tags(), (one: Tag) => one.name());
        case 'milestones':
            return counted(asked.milestones('all'), (one: Milestone) => one.number());
        default:
            throw new TypeError('no listing is counted so');
    }
}

/** The listing `of` names, asked again by `validators`. */
function relist(asked: Repository, value: unknown): Flow<unknown> {
    const read = fields(value, ['of', 'validators']);
    const validators = list(read['validators']).map((one) => {
        const { etag, last_modified } = fields(one, ['etag', 'last_modified']);
        return new Validators(
            etag === null ? undefined : text(etag),
            last_modified === null ? undefined : text(last_modified),
        );
    });
    const again = <T>(listing: Listing<T>, key: (item: T) => unknown): Flow<unknown> =>
        relisted(listing.relisted(validators), key);
    switch (text(read['of'])) {
        case 'issues':
            return again(asked.issues('all'), (one: Issue) => one.number());
        case 'pulls':
            return again(asked.pulls('all'), (one: PullRequest) => one.number());
        case 'releases':
            return again(asked.releases(), (one: Release) => one.tag());
        case 'tags':
            return again(asked.tags(), (one: Tag) => one.name());
        case 'milestones':
            return again(asked.milestones('all'), (one: Milestone) => one.number());
        default:
            throw new TypeError('no listing is relisted so');
    }
}

/** `json` as the JSON it is, each number as the one it writes. */
function plain(json: Json): unknown {
    if (json instanceof JsonNumber) {
        return Number(json.written);
    }
    if (json instanceof JsonObject) {
        return Object.fromEntries(json.members().map(([name, member]) => [name, plain(member)]));
    }
    return Array.isArray(json) ? json.map(plain) : json;
}

/** An error a GraphQL answer lists, as a `graphql` call writes it. */
function unresolvedIn(error: Unresolved): unknown {
    return { message: error.message() ?? null, kind: error.kind() ?? null, path: error.path() };
}

/** The query `value` names, asked of the repository's forge. */
function query(asked: Repository, value: unknown): Flow<unknown> {
    const read = fields(value, ['query', 'variables', 'mutation', 'at']);
    const at = read['at'];
    const api = at === undefined ? asked.api() : asked.api().graphqlAt(text(at));
    const variables = read['variables'] as Variables;
    const querying =
        read['mutation'] === true
            ? api.graphqlMutation(text(read['query']), variables)
            : api.graphql(text(read['query']), variables);
    return writing(querying, (found: Answered) => {
        const limit = found.rateLimit();
        return {
            data: found.data() === undefined ? null : plain(found.data() ?? null),
            errors: found.errors().map(unresolvedIn),
            rate_limit:
                limit === undefined
                    ? null
                    : {
                          limit: limit.limit(),
                          remaining: limit.remaining(),
                          used: limit.used() ?? null,
                          reset: time(limit.reset()),
                          cost: limit.cost() ?? null,
                      },
        };
    });
}

/** The listing of the connection `value` names, each node written as it was answered. */
function connect(asked: Repository, value: unknown): Flow<unknown> {
    const read = fields(value, ['query', 'variables', 'at']);
    const at = list(read['at']).map(text);
    const listing = asked.api().connection(text(read['query']), read['variables'] as Variables, at);
    return writing(listing, (found: Listed<Json> | undefined) =>
        found === undefined ? null : { found: found.items().map(plain), whole: found.whole() },
    );
}

/** A release a batch found, as `answer/…` writes one. */
function release(found: Release): unknown {
    return {
        tag: found.tag(),
        name: found.name() ?? null,
        body: found.body() ?? null,
        draft: found.draft(),
        prerelease: found.prerelease() ?? null,
        upcoming: found.upcoming() ?? null,
        url: found.url(),
        created: time(found.created()),
        published: time(found.published()),
    };
}

/** The batch `value` names, each member it finds written with its releases and tags. */
function batched(asked: Repository, value: unknown): Flow<unknown> {
    const read = fields(value, ['members', 'releases', 'tags', 'fields']);
    const members = list(read['members']).map((named): Member => {
        const member = fields(named, ['path', 'project']);
        return member['path'] === undefined
            ? { project: number(member['project']) }
            : { path: text(member['path']) };
    });
    const asking = read['fields'] === undefined ? 'light' : text(read['fields']);
    if (asking !== 'light' && asking !== 'full') {
        throw new TypeError('no batch asks those fields');
    }
    let batch: Batch = asked.api().batch(members).fields(asking);
    if (read['releases'] !== undefined && number(read['releases']) > 0) {
        batch = batch.releases(number(read['releases']));
    }
    if (read['tags'] !== undefined && number(read['tags']) > 0) {
        batch = batch.tags(number(read['tags']));
    }
    return writing(batch, (found: (Watched | undefined)[]) =>
        found.map((watched) =>
            watched === undefined
                ? null
                : {
                      id: watched.id(),
                      url: watched.url() ?? null,
                      releases: watched.releases().map(release),
                      tags: watched.tags().map(restWritten),
                  },
        ),
    );
}

/** The calls of the core past those `answer.ts` names, the flow each makes, and what it finds. */
export const core: Calls = {
    calls: ['relisted', 'dated', 'counted', 'graphql', 'connection', 'batch'],
    flow: (asked, name, value) => {
        switch (name) {
            case 'relisted':
                return relist(asked, value);
            case 'dated':
                return date(asked, value);
            case 'counted':
                return count(asked, value);
            case 'graphql':
                return query(asked, value);
            case 'connection':
                return connect(asked, value);
            case 'batch':
                return batched(asked, value);
            default:
                throw new TypeError('the core names no such call');
        }
    },
    written: (found) => {
        if (found instanceof Writing) {
            return found.write();
        }
        return found instanceof Written ? found.written() : undefined;
    },
};

/**
 * What a `host/…` case finds: the forge `host` is, where the input names a host alone; the API
 * `forge` answers at on `host`, where it names both; or whether `api` is a server of `forge`'s own,
 * where it names those. Each is `null` where the input does not ask it, the forge also where the
 * host is of no forge known.
 */
export function host(input: Fields): unknown {
    const forge = input['forge'] === undefined ? undefined : forgeNamed(text(input['forge']));
    const [named, api] = [input['host'], input['api']];
    if (forge === undefined && named !== undefined && api === undefined) {
        return { forge: forgeOf(text(named)) ?? null, api: null, server: null };
    }
    if (forge !== undefined && named !== undefined && api === undefined) {
        return { forge: null, api: apiOf(forge, text(named)), server: null };
    }
    if (forge !== undefined && named === undefined && api !== undefined) {
        return { forge: null, api: null, server: isServer(forge, text(api)) };
    }
    throw new TypeError('a host case names a host, a forge and a host, or a forge and an API');
}

/**
 * The answer `status` with `headers` and `body`, read within `most` bytes where the case names them;
 * one whose body is `null` was longer than a limit the case does not name.
 */
export function within(
    status: number,
    headers: readonly (readonly [string, string])[],
    body: unknown,
    most: unknown,
): HttpResponse {
    const answered = { status, headers };
    if (body === null || body === undefined) {
        return { ...answered, body: null };
    }
    const whole = text(body);
    if (most === undefined) {
        return { ...answered, body: whole };
    }
    const mostBytes = number(most);
    const kept = new TextEncoder().encode(whole).length <= mostBytes ? whole : null;
    return { ...answered, body: kept, mostBytes };
}
