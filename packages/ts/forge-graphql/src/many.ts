// Many files read at one commit, each with the revision a write names.
//
// GitHub's GraphQL API reads a hundred files in one query, each blob with its sha, which is the
// revision a write compares. It says of a link the path it leads to, of a file that is not text
// nothing, and of a long one a part, so what it does not hold whole as a plain file is read through
// the REST API, whose answer says which it is. GitLab's says no commit a file was last changed by,
// which is what its writes compare, and Forgejo has no such API: on both each file is one request.

import { thrownAs } from '@nightworksio/lunarlight-shared';
import {
    File,
    type Flow,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    type ReadFile,
    type Repository,
    Revision,
    type Send,
    type Step,
} from '@nightworksio/lunarlight-forge';
import type { SentMembers } from '@nightworksio/lunarlight-forge/family/ask';
import { graphqlRequest } from '@nightworksio/lunarlight-forge/family/graphql';
import { run } from '@nightworksio/lunarlight-http';
import { type Json, JsonNumber } from '@nightworksio/lunarlight-json';

import { LINK } from './commit.ts';
import { memberOf } from './member.ts';
import { type Answered, answered } from './query.ts';
import { MOST_TEXTS, textOf } from './texts.ts';

/**
 * What a read of many files found at one path: the file; `nothing`, where nothing is there;
 * `not_a_file`, where what is there is a directory, a link or a submodule; or `too_long`, where the
 * file is longer than an answer is read within, or than the operator of a Forgejo lets it answer.
 *
 * Whoever may write to a branch may put anything at a path of it, so what is no file, or is too
 * long to read, is told of its own path and leaves the rest read.
 */
export type FileRead = File | 'nothing' | 'not_a_file' | 'too_long';

/** The paths asked, one at least. */
type Paths = readonly [string, ...string[]];

/**
 * The flow that reads many files at one commit: what is at each path, in the order asked, a file
 * with the {@link Revision} a write names to replace it.
 *
 * On GitHub one query reads them all, and each it does not hold whole as a plain file is read
 * through the REST API, as every one is where the token may not use the GraphQL API. A file the
 * query read carries no `ETag`.
 *
 * Each request changes nothing, so it may be sent again where it failed in a way that may pass.
 */
export class ReadingFiles implements Flow<FileRead[]> {
    readonly #paths: Paths;
    // The flow that reads the file at a path through the REST API.
    readonly #file: (path: string) => ReadFile;
    // The query that reads them all, where the forge has one.
    readonly #query: HttpRequest | undefined;
    #read: (FileRead | undefined)[] = [];
    // The file being read through the REST API, and none while the query is answered.
    #reading: readonly [number, ReadFile] | undefined;

    /** @internal */
    constructor(paths: Paths, file: (path: string) => ReadFile, query: HttpRequest | undefined) {
        this.#paths = paths;
        this.#file = file;
        this.#query = query;
    }

    start(): HttpRequest {
        this.#read = this.#paths.map(() => undefined);
        this.#reading = undefined;
        return this.#query ?? this.#ask(0, this.#paths[0]);
    }

    /**
     * @throws {ForgeError} as a read of one file is refused, but where what is at its path is no
     *   file or is too long to read, which is found of that path
     */
    answer(response: HttpResponse): Step<FileRead[]> {
        if (this.#reading === undefined) {
            this.#queried(response);
            return this.#next();
        }
        const [at, file] = this.#reading;
        let read: FileRead;
        try {
            const step = file.answer(response);
            if (step.act === 'send') {
                return step;
            }
            read = step.found ?? 'nothing';
        } catch (error) {
            // All that reading an answer throws.
            const { kind } = thrownAs(error, ForgeError);
            if (kind !== 'not_a_file' && kind !== 'too_long') {
                throw error;
            }
            read = kind;
        }
        this.#read[at] = read;
        return this.#next();
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<FileRead[]> {
        return run(this, send);
    }

    /**
     * Keeps each file the query's answer holds whole.
     *
     * @throws {ForgeError} where the forge may answer the query later: one that refuses it is asked
     *   for each file in a request of its own
     */
    #queried(response: HttpResponse): void {
        let found: Answered;
        try {
            found = answered('github', response);
        } catch (error) {
            // All that reading an answer throws.
            if (thrownAs(error, ForgeError).transient()) {
                throw error;
            }
            return;
        }
        const commit = memberOf(memberOf(found.data(), 'repository'), 'object');
        this.#read = this.#paths.map((path, at) => whole(path, memberOf(commit, `f${String(at)}`)));
    }

    /**
     * The request of the first file that is not read yet, or what was read of each where none is
     * left.
     */
    #next(): Step<FileRead[]> {
        for (const [at, path] of this.#paths.entries()) {
            if (this.#read[at] === undefined) {
                return { act: 'send', request: this.#ask(at, path) };
            }
        }
        return { act: 'done', found: this.#read as FileRead[] };
    }

    /** The request of the file at `path`, the one of index `at`, which is being read after it. */
    #ask(at: number, path: string): HttpRequest {
        const file = this.#file(path);
        this.#reading = [at, file];
        return file.start();
    }
}

/**
 * The file at `path`, where `entry`, what GitHub's GraphQL API says is there, is a plain one whose
 * text it holds whole.
 */
function whole(path: string, entry: Json | undefined): File | undefined {
    const blob = memberOf(entry, 'object');
    const mode = memberOf(entry, 'mode');
    const sha = memberOf(blob, 'oid');
    const plain =
        memberOf(entry, 'type') === 'blob' && mode instanceof JsonNumber && mode.written !== LINK;
    const held = memberOf(blob, 'isBinary') === false && memberOf(blob, 'isTruncated') === false;
    const content = textOf(memberOf(blob, 'text'), memberOf(blob, 'byteSize'));
    if (!plain || !held || content === undefined || typeof sha !== 'string') {
        return undefined;
    }
    return new File(path, sha, new Revision(sha), content);
}

/**
 * GitHub's query, and its variables, of the file at each of `paths` at the commit `reference` names
 * in the repository at `path`, each under an alias of its own. The commit is named once, so every
 * file is of one commit where `reference` is a branch that moves meanwhile.
 */
function query(path: string, reference: string, paths: readonly string[]): [string, SentMembers] {
    const owner = path.slice(0, path.indexOf('/'));
    const name = path.slice(path.indexOf('/') + 1);
    let declared = '$owner: String!, $name: String!, $at: String!';
    let fields = '';
    const variables: Record<string, string> = { owner, name, at: reference };
    paths.forEach((file, at) => {
        const index = String(at);
        declared += `, $p${index}: String!`;
        fields += ` f${index}: file(path: $p${index}) { type mode object { ... on Blob { oid text isBinary isTruncated byteSize } } }`;
        variables[`p${index}`] = file;
    });
    return [
        `query(${declared}) { repository(owner: $owner, name: $name) { object(expression: $at) { ... on Commit {${fields} } } } }`,
        variables,
    ];
}

/**
 * The flow that reads the file at each of `paths` of `repository` at `reference`, a commit, a branch
 * or a tag, with the revision a write names to replace it: on GitHub in one query of its GraphQL
 * API, and elsewhere in a request each, as the core's `file` reads one.
 *
 * A caller that names a commit reads every file as of that commit. One that names a branch may be
 * answered files of two commits where it moves between two requests.
 *
 * @throws {ForgeError} `empty` where `paths` is empty; `too_many` where it holds more than
 *   {@link MOST_TEXTS}; `bad_name` where `reference` is empty or longer than is read; and
 *   `bad_path` where a path is not a file's
 */
export function readFiles(
    repository: Repository,
    reference: string,
    paths: readonly string[],
): ReadingFiles {
    if (paths.length > MOST_TEXTS) {
        throw new ForgeError('too_many');
    }
    const file = (path: string): ReadFile => repository.file(reference, path);
    // Each is held to what a file's path is before any is asked for.
    paths.forEach(file);
    const [first, ...rest] = paths;
    if (first === undefined) {
        throw new ForgeError('empty');
    }
    const asked: Paths = [first, ...rest];
    if (repository.forge() !== 'github') {
        return new ReadingFiles(asked, file, undefined);
    }
    const [written, variables] = query(repository.path(), reference, asked);
    const request = graphqlRequest(repository.api(), written, variables);
    return new ReadingFiles(asked, file, request.with({ repeatable: true }));
}
