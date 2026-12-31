// What this package answers for a vector of `vectors/forge/` whose call is of its family, through
// the core's runner: the shapes are written at the head of `crates/lunarlight-forge/tests/vectors.rs`,
// and each call's in `crates/lunarlight-forge/tests/vectors/core.rs`.

import { base64, fromBase64 } from '@nightworksio/lunarlight-encoding';
import { type Json, JsonNumber, JsonObject } from '@nightworksio/lunarlight-json';
import type { Flow, Listed, Release, Repository } from '@nightworksio/lunarlight-forge';

import { fields, list, number, optional, text } from '../../tools/vectors.ts';
import type { Answer } from '../../tools/vectors.ts';
import { answerWith, authorOf, changing } from '../../forge/test/answer.ts';
import { writing } from '../../forge/test/extra/core.ts';
import { time } from '../../forge/test/item.ts';
import { restWritten } from '../../forge/test/rest.ts';
import {
    type Answered,
    type Batch,
    type Found,
    type Member,
    type Variables,
    FileAt,
    Files,
    Unresolved,
    batch,
    commitAt,
    commitFilesGraphed,
    connection,
    foundBranch,
    graphql,
    graphqlMutation,
    replaceTree,
    tagsNewestFirst,
    readFiles,
    texts,
} from '../src/index.ts';
import { graphql as family } from './family.ts';

/** The places a refusal names beside its kind, as the core's runner names them. */
export { places } from '../../forge/test/answer.ts';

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
            ? graphqlMutation(api, text(read['query']), variables)
            : graphql(api, text(read['query']), variables);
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
    const listing = connection(
        asked.api(),
        text(read['query']),
        read['variables'] as Variables,
        at,
    );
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
        const asking = fields(named, ['path', 'project']);
        return asking['path'] === undefined
            ? { project: number(asking['project']) }
            : { path: text(asking['path']) };
    });
    const asking = read['fields'] === undefined ? 'light' : text(read['fields']);
    if (asking !== 'light' && asking !== 'full') {
        throw new TypeError('no batch asks those fields');
    }
    let batching: Batch = batch(asked.api(), members).fields(asking);
    if (read['releases'] !== undefined && number(read['releases']) > 0) {
        batching = batching.releases(number(read['releases']));
    }
    if (read['tags'] !== undefined && number(read['tags']) > 0) {
        batching = batching.tags(number(read['tags']));
    }
    return writing(batching, (found: Found[]) => found.map(member));
}

/** What a batch found of a member. */
function member(found: Found): unknown {
    if (found === undefined) {
        return null;
    }
    if (found instanceof Unresolved) {
        return { refused: unresolvedIn(found) };
    }
    return {
        id: found.id(),
        url: found.url() ?? null,
        releases: found.releases().map(release),
        tags: found.tags().map(restWritten),
    };
}

/** The branch, the files and the head a write from a known head names. */
function known(value: unknown): [string, Files, string] {
    const read = fields(value, ['branch', 'head', 'message', 'files', 'author', 'committer']);
    let files = Files.new(text(read['message']));
    if (read['author'] !== undefined) {
        files = files.by(authorOf(read['author']));
    }
    if (read['committer'] !== undefined) {
        files = files.committedBy(authorOf(read['committer']));
    }
    for (const one of list(read['files'])) {
        const file = fields(one, ['path', 'content', 'base64']);
        const path = text(file['path']);
        if (file['content'] !== undefined) {
            files = files.hold(path, text(file['content']));
        } else if (file['base64'] === undefined) {
            files = files.remove(path);
        } else {
            const bytes = fromBase64(text(file['base64']));
            if (bytes === undefined) {
                throw new TypeError('a file holds no base64');
            }
            files = files.hold(path, bytes);
        }
    }
    return [text(read['branch']), files, optional(read['head']) ?? ''];
}

/** The flow the call `name` makes of `value` on `asked`. */
function flow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    switch (name) {
        case 'graphql':
            return query(asked, value);
        case 'connection':
            return connect(asked, value);
        case 'batch':
            return batched(asked, value);
        case 'commit_files_graphed':
            return writing(commitFilesGraphed(asked, ...changing(value)), (found) => ({
                commit: found.commit(),
            }));
        case 'commit_at':
            return writing(commitAt(asked, ...known(value)), (found) => ({
                commit: found.commit(),
            }));
        case 'replace_tree':
            return writing(replaceTree(asked, ...known(value)), (found) => ({
                commit: found.commit(),
            }));
        case 'found_branch': {
            const [branch, files] = known(value);
            return writing(foundBranch(asked, branch, files), (found) => ({
                commit: found.commit(),
            }));
        }
        case 'tags_newest_first':
            fields(value, []);
            return tagsNewestFirst(asked);
        case 'texts': {
            const files = list(value).map((asking) => {
                const file = fields(asking, ['reference', 'path']);
                return new FileAt(text(file['reference']), text(file['path']));
            });
            return writing(texts(asked, files), (found) =>
                found.map((bytes) => (bytes === undefined ? null : base64(bytes))),
            );
        }
        case 'read_files': {
            const { reference, paths } = fields(value, ['reference', 'paths']);
            const flow = readFiles(asked, text(reference), list(paths).map(text));
            return writing(flow, (found) =>
                found.map((read) =>
                    typeof read === 'string'
                        ? { read }
                        : {
                              read: 'file',
                              path: read.path(),
                              sha: read.sha(),
                              revision: read.revision().asStr(),
                              base64: base64(read.content()),
                          },
                ),
            );
        }
        default:
            throw new TypeError(`no call of this family is named ${name}`);
    }
}

/** What this package answers for `input`, by what it does. */
export const answer: Answer = answerWith({
    calls: family.calls,
    flow,
    // Each flow's found is written by `writing`, which the core's runner reads.
    written: () => undefined,
});
