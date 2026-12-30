// Many files read in one query of a forge's GraphQL API, where it has one.
//
// A caller that reads every file below a directory reads each through the REST API with a request
// of its own. GitHub's GraphQL API reads a blob by an expression, a reference, `:` and its path,
// many under aliases of one query; GitLab's reads the blobs of many paths at one reference. Each
// answers a blob's text alone, so a file that is not text, that the answer does not hold whole, or
// that it does not hold at all is found as none, for the caller to read through the REST API as any
// file is. Forgejo has no GraphQL API.

import { isDigit, utf8 } from '@nightworksio/lunarlight-shared';
import {
    type Flow,
    type Forge,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    type Repository,
    type Send,
    type Step,
} from '@nightworksio/lunarlight-forge';
import { type SentMembers, queried } from '@nightworksio/lunarlight-forge/family/ask';
import { checkedPath } from '@nightworksio/lunarlight-forge/family/files';
import { graphqlRequest } from '@nightworksio/lunarlight-forge/family/graphql';
import { run } from '@nightworksio/lunarlight-http';
import { type Json, JsonNumber } from '@nightworksio/lunarlight-json';

import { memberOf } from './member.ts';
import { answered } from './query.ts';

/**
 * The most files one query reads: as many as GitHub answers items of a connection, and GitLab a
 * page of its blobs.
 */
export const MOST_TEXTS = 100;

/** One file a read of many asks for: its path, at a reference, a branch, a tag or a commit. */
export class FileAt {
    readonly #reference: string;
    readonly #path: string;

    /** The file at `path` at `reference`. */
    constructor(reference: string, path: string) {
        this.#reference = reference;
        this.#path = path;
    }

    /** The reference it is read at. */
    reference(): string {
        return this.#reference;
    }

    /** Its path. */
    path(): string {
        return this.#path;
    }
}

/**
 * The flow that reads many files in one query of the forge's GraphQL API: the bytes of each, in the
 * order asked, or none where the answer does not hold it whole as text, for the caller to read
 * through the REST API.
 *
 * Its query changes nothing, so its request may be sent again where it failed in a way that may
 * pass.
 */
export class ReadingTexts implements Flow<(Uint8Array | undefined)[]> {
    readonly #forge: Forge;
    readonly #files: readonly FileAt[];
    readonly #request: HttpRequest;

    /** @internal */
    constructor(forge: Forge, files: readonly FileAt[], request: HttpRequest) {
        this.#forge = forge;
        this.#files = files;
        this.#request = request;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} as a query of {@link graphql} is refused: a token that may not use the
     *   GraphQL API is refused as the forge says, and the caller reads each file through the REST
     *   API
     */
    answer(response: HttpResponse): Step<(Uint8Array | undefined)[]> {
        const data = answered(this.#forge, response).data();
        return { act: 'done', found: read(this.#forge, data, this.#files) };
    }

    /** What the flow finds, its request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<(Uint8Array | undefined)[]> {
        return run(this, send);
    }
}

/** GitLab's query of the blobs of many paths at one reference. */
const GITLAB =
    'query($path: ID!, $ref: String!, $paths: [String!]!) { project(fullPath: $path) { ' +
    'repository { blobs(ref: $ref, paths: $paths, first: 100) { nodes { path rawTextBlob size } ' +
    '} } } }';

/**
 * The flow that reads each of `files` of `repository` in one query of the forge's GraphQL API,
 * where it has one that reads them: GitHub's, each at its own reference, and GitLab's, all at one.
 *
 * @throws {ForgeError} `empty` where `files` is empty; `too_many` where it holds more than
 *   {@link MOST_TEXTS}; `bad_name` where a reference is empty or longer than is read, and
 *   `bad_path` where a path is not a file's; and `unsupported` where the forge has no GraphQL API
 *   that reads them: on Forgejo, for a GitLab project named by its number, which GitLab's GraphQL
 *   API names by its path, and on GitLab for files at more than one reference
 */
export function texts(repository: Repository, files: readonly FileAt[]): ReadingTexts {
    const first = files[0];
    if (first === undefined) {
        throw new ForgeError('empty');
    }
    if (files.length > MOST_TEXTS) {
        throw new ForgeError('too_many');
    }
    for (const file of files) {
        queried(file.reference());
        checkedPath(file.path());
    }
    const forge = repository.forge();
    const path = repository.path();
    let asked: [string, SentMembers];
    if (forge === 'github') {
        asked = github(path, files);
    } else {
        const one = files.every((file) => file.reference() === first.reference());
        if (forge === 'forgejo' || !path.includes('/') || !one) {
            throw new ForgeError('unsupported');
        }
        const paths = files.map((file) => file.path());
        asked = [GITLAB, { path, ref: first.reference(), paths }];
    }
    const request = graphqlRequest(repository.api(), ...asked);
    return new ReadingTexts(forge, [...files], request.with({ repeatable: true }));
}

/**
 * GitHub's query, and its variables, of each of `files` of the repository at `path`: each a blob by
 * its expression, under an alias of its own.
 */
function github(path: string, files: readonly FileAt[]): [string, SentMembers] {
    const owner = path.slice(0, path.indexOf('/'));
    const name = path.slice(path.indexOf('/') + 1);
    let declared = '$owner: String!, $name: String!';
    let fields = '';
    const variables: Record<string, string> = { owner, name };
    files.forEach((file, at) => {
        const alias = `f${String(at)}`;
        declared += `, $${alias}: String!`;
        fields += ` ${alias}: object(expression: $${alias}) { ... on Blob { text isBinary isTruncated byteSize } }`;
        variables[alias] = `${file.reference()}:${file.path()}`;
    });
    return [
        `query(${declared}) { repository(owner: $owner, name: $name) {${fields} } }`,
        variables,
    ];
}

/**
 * What `data`, `forge`'s answer to the query of each of `files`, holds of each: its bytes, or none
 * where the file is to be read through the REST API.
 */
function read(
    forge: Forge,
    data: Json | undefined,
    files: readonly FileAt[],
): (Uint8Array | undefined)[] {
    if (forge === 'github') {
        const repository = memberOf(data, 'repository');
        return files.map((_, at) => {
            const blob = memberOf(repository, `f${String(at)}`);
            const whole =
                memberOf(blob, 'isBinary') === false && memberOf(blob, 'isTruncated') === false;
            return whole ? textOf(memberOf(blob, 'text'), memberOf(blob, 'byteSize')) : undefined;
        });
    }
    const blobs = memberOf(memberOf(memberOf(data, 'project'), 'repository'), 'blobs');
    const nodes = memberOf(blobs, 'nodes');
    const read = new Map<string, Uint8Array>();
    // What is no list of nodes holds no blob.
    if (Array.isArray(nodes)) {
        for (const node of nodes as readonly Json[]) {
            const path = memberOf(node, 'path');
            const content = textOf(memberOf(node, 'rawTextBlob'), memberOf(node, 'size'));
            if (typeof path === 'string' && content !== undefined) {
                read.set(path, content);
            }
        }
    }
    return files.map((file) => {
        const content = read.get(file.path());
        read.delete(file.path());
        return content;
    });
}

/**
 * The bytes of `content`, a blob's text, where it holds as many as `size` says the blob does.
 *
 * @internal
 */
export function textOf(content: Json | undefined, size: Json | undefined): Uint8Array | undefined {
    if (typeof content !== 'string') {
        return undefined;
    }
    const bytes = utf8(content);
    return sizeOf(size) === BigInt(bytes.length) ? bytes : undefined;
}

/**
 * A blob's `size`: a whole number, or the decimal text of one, as GitLab writes a large number,
 * read as Rust's `u64` reads it, with a `+` before it or none.
 */
function sizeOf(size: Json | undefined): bigint | undefined {
    let written: string;
    if (typeof size === 'string') {
        written = size.startsWith('+') ? size.slice(1) : size;
    } else if (size instanceof JsonNumber) {
        written = size.written;
    } else {
        return undefined;
    }
    const digits = Array.from(written).every((character) => isDigit(character.codePointAt(0)));
    return written !== '' && digits ? BigInt(written) : undefined;
}
