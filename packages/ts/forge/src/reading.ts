// One file on a branch read with what a write names to replace it and the `ETag` it was answered
// with, as each forge answers it.

import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    Validators,
    percentEncode,
    replacing,
    run,
} from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

import type { Repository } from './repository.ts';
import { checked, checkedBody } from './answer.ts';
import { ForgeError } from './error.ts';
import { File, GITHUB_RAW, HEAD, Revision, bytesOf, checkedPath, pathSegments } from './files.ts';
import { escaped, queried } from './names.ts';
import { malformed, maybeText, members, number, root, text } from './read.ts';

/**
 * The bytes `text` holds as base64, which GitHub breaks into lines, and the forge said are `size`
 * long: only base64 as an encoder writes it, as the Rust crate reads it.
 *
 * @throws {ForgeError} `malformed` where it is not base64, or holds another length
 */
function decoded(text: string, size: number): Uint8Array {
    const bytes = fromBase64(text.replaceAll(/[\n\r]/gu, ''));
    if (bytes === undefined) {
        throw malformed();
    }
    return sized(bytes, size);
}

/**
 * `bytes`, whose length the forge said was `size`.
 *
 * @throws {ForgeError} `malformed` where it is another length
 */
function sized(bytes: Uint8Array, size: number): Uint8Array {
    if (bytes.length !== size) {
        throw malformed();
    }
    return bytes;
}

/**
 * The flow that reads a file on a branch: it, or nothing where there is no such file, branch or
 * repository, or none the token is shown.
 *
 * Where GitHub's answer holds none of the file's bytes, as it holds none of a file past 1 MB, they
 * are asked of its blob, by the sha that answer gave, so they are the bytes of that sha and of no
 * later write, and the file carries the `ETag` of the answer that gave it.
 */
export class ReadFile implements Flow<File | undefined> {
    readonly #repository: Repository;
    readonly #path: string;
    readonly #request: HttpRequest;
    #blob: readonly [string, number, string | undefined] | undefined;

    /** @internal */
    constructor(repository: Repository, path: string, request: HttpRequest) {
        this.#repository = repository;
        this.#path = path;
        this.#request = request;
    }

    /**
     * The flow that reads the file at `path` of `repository` at `reference`, a branch, a tag or a
     * commit, or on the default branch where it names none, with what a write names to replace it:
     * GitHub and Forgejo are asked with no reference, and GitLab, which must be asked one, for its
     * `HEAD`.
     *
     * @internal
     * @throws {ForgeError} `bad_path` where `path` is not a file's path, and `bad_name` where
     *   `reference` is empty or longer than is read
     */
    static at(repository: Repository, path: string, reference?: string): ReadFile {
        const checked = checkedPath(path);
        const named = reference === undefined ? undefined : queried(reference);
        let tail: string;
        if (repository.forge() === 'gitlab') {
            tail = `/repository/files/${escaped(checked)}?ref=${named ?? HEAD}`;
        } else {
            const at = named === undefined ? '' : `?ref=${named}`;
            tail = `/contents/${pathSegments(checked)}${at}`;
        }
        const request = repository.api().request('GET', repository.url() + tail);
        return new ReadFile(repository, checked, request);
    }

    start(): HttpRequest {
        this.#blob = undefined;
        return this.#request;
    }

    /**
     * @throws {ForgeError} where the forge refuses, answers what is too long or not a file's
     *   contents, or holds other than a file at the path: `not_a_file`. Forgejo answers none of the
     *   bytes of a file past its operator's `[api] DEFAULT_MAX_BLOB_SIZE`, which is `too_long`.
     */
    answer(response: HttpResponse): Step<File | undefined> {
        const forge = this.#repository.forge();
        const blob = this.#blob;
        if (blob !== undefined) {
            this.#blob = undefined;
            const [sha, size, etag] = blob;
            const content = sized(bytesOf(checkedBody(forge, response)), size);
            const file = new File(this.#path, sha, new Revision(sha), content, etag);
            return { act: 'done', found: file };
        }
        if (response.status === 404) {
            return { act: 'done', found: undefined };
        }
        const etag = Validators.of(response).etag;
        const body = checked(forge, response);
        if (forge === 'gitlab') {
            return { act: 'done', found: this.#lab(body, etag) };
        }
        const read = this.#hub(body, etag);
        if (read instanceof File) {
            return { act: 'done', found: read };
        }
        const [sha, size] = read;
        // Forgejo leaves out what its operator's limit holds back, and no limit of ours held;
        // GitHub's blob is past the most this reads, which held.
        if (forge !== 'github') {
            throw new ForgeError('too_long');
        }
        const most = this.#repository.api().readWithin().mostAnswer();
        if (size > most) {
            throw new ForgeError('too_long', { mostBytes: most });
        }
        this.#blob = [sha, size, etag];
        const asked = this.#repository
            .api()
            .request('GET', `${this.#repository.url()}/git/blobs/${percentEncode(sha)}`);
        return { act: 'send', request: replacing(asked, 'Accept', SecretText.of(GITHUB_RAW)) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<File | undefined> {
        return run(this, send);
    }

    /**
     * The file GitHub's or Forgejo's contents API answered with, or the sha and the size of one it
     * answered without its bytes.
     */
    #hub(body: string, etag: string | undefined): File | readonly [string, number] {
        const node = root(body);
        if (node.kind === 'array') {
            throw new ForgeError('not_a_file');
        }
        const found = members(node);
        const type = text(found, 'type');
        const sha = text(found, 'sha');
        const size = number(found, 'size');
        const content = maybeText(found, 'content') ?? '';
        if (type !== 'file') {
            throw new ForgeError('not_a_file');
        }
        if (content === '' && size > 0) {
            return [sha, size];
        }
        return new File(this.#path, sha, new Revision(sha), decoded(content, size), etag);
    }

    /** The file GitLab's repository files API answered with. */
    #lab(body: string, etag: string | undefined): File {
        const found = members(root(body));
        const sha = text(found, 'blob_id');
        const revision = text(found, 'last_commit_id');
        const size = number(found, 'size');
        const encoding = text(found, 'encoding');
        const content = text(found, 'content');
        if (encoding !== 'base64') {
            throw malformed();
        }
        return new File(this.#path, sha, new Revision(revision), decoded(content, size), etag);
    }
}
