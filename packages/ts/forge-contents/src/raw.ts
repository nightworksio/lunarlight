// A file's bytes as they are, read with no more of it than them, and read again only where they
// changed: the forge is asked with the `ETag` it answered them with, and answers `304` where they
// are as they were.

import {
    type Flow,
    type Forge,
    type HttpRequest,
    type HttpResponse,
    type Repository,
    type Send,
    type Step,
    Validators,
} from '@nightworksio/lunarlight-forge';
import { checkedBody } from '@nightworksio/lunarlight-forge/family/answer';
import { accepting, escaped, get, queried } from '@nightworksio/lunarlight-forge/family/ask';
import {
    GITHUB_RAW,
    HEAD,
    checkedPath,
    pathSegments,
    utf8,
} from '@nightworksio/lunarlight-forge/family/files';
import { run } from '@nightworksio/lunarlight-http';

/**
 * A file's bytes as they are, and the `ETag` the forge answered them with.
 *
 * Its JSON shows its content by its length alone: a file may hold anything, a credential among it.
 */
export class Raw {
    readonly #content: Uint8Array;
    readonly #etag: string | undefined;

    /** @internal */
    constructor(content: Uint8Array, etag: string | undefined) {
        this.#content = content;
        this.#etag = etag;
    }

    /** Its bytes, a copy: what a caller changes in it is not the file's. */
    content(): Uint8Array {
        return this.#content.slice();
    }

    /**
     * The `ETag` the forge answered them with, where it answered one a request can carry back: what
     * a later read is {@link ReadRaw.conditional} on.
     */
    etag(): string | undefined {
        return this.#etag;
    }

    /** Its content by its length alone, and its `ETag`. */
    toJSON(): { content: string; etag: string | undefined } {
        return { content: `${String(this.#content.length)} bytes`, etag: this.#etag };
    }
}

/**
 * What a read of a file's bytes found: them, or `unchanged` where they are as they were when the
 * forge answered the `ETag` the read was conditional on.
 */
export type RawRead = Raw | 'unchanged';

/**
 * The flow that reads a file's bytes as they are: them, or nothing where there is no such file,
 * reference or repository, or none the token is shown. That they are unchanged is an answer of
 * {@link ReadRaw.conditional}'s flow alone.
 */
export class ReadRaw implements Flow<Raw | undefined> {
    readonly #forge: Forge;
    readonly #request: HttpRequest;

    /** @internal */
    constructor(forge: Forge, request: HttpRequest) {
        this.#forge = forge;
        this.#request = request;
    }

    /**
     * The same read, of the bytes alone where they are not those the forge answered `etag` with: an
     * `If-None-Match`, which every forge answers `304` where they are, and which is left out where
     * no header can carry it. A `304` to a request that carries none is refused, as the forge then
     * said that nothing changed since nothing.
     */
    conditional(etag: string): RereadRaw {
        return new RereadRaw(this, new Validators(etag));
    }

    start(): HttpRequest {
        return this.#request;
    }

    /** @throws {ForgeError} where the forge refuses, or answers more than the request reads: `too_long` */
    answer(response: HttpResponse): Step<Raw | undefined> {
        if (response.status === 404) {
            return { act: 'done', found: undefined };
        }
        const body = checkedBody(this.#forge, response);
        const content = typeof body === 'string' ? utf8(body) : body.slice();
        return { act: 'done', found: new Raw(content, Validators.of(response).etag) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Raw | undefined> {
        return run(this, send);
    }
}

/**
 * The flow that reads a file's bytes again, as {@link ReadRaw.conditional} makes it: them, or that
 * they are as they were, or nothing where there is no such file, reference or repository, or none
 * the token is shown.
 */
export class RereadRaw implements Flow<RawRead | undefined> {
    readonly #read: ReadRaw;
    /** The `ETag` they were answered with, where a header can carry it. */
    readonly #held: Validators;

    /** @internal */
    constructor(read: ReadRaw, held: Validators) {
        this.#read = read;
        this.#held = held;
    }

    start(): HttpRequest {
        return this.#held.asked(this.#read.start());
    }

    /**
     * @throws {ForgeError} as {@link ReadRaw.answer} says, and where the forge answers `304` to a
     *   request that carried no `ETag`: `answered`
     */
    answer(response: HttpResponse): Step<RawRead | undefined> {
        return this.#held.unchanged(response)
            ? { act: 'done', found: 'unchanged' }
            : this.#read.answer(response);
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<RawRead | undefined> {
        return run(this, send);
    }
}

/**
 * The flow that reads the bytes of the file at `path` of `repository` at `reference`, a branch, a
 * tag or a commit, or on the default branch where it names none: them alone, as they are, with no
 * sha or revision, which `Repository.file` reads. A caller that reads a file again and again asks
 * {@link ReadRaw.conditional} on what it read before.
 *
 * GitHub answers the bytes of a file of up to 100 MB so, Forgejo and GitLab of any.
 *
 * @throws {ForgeError} `bad_name` where `reference` is empty or longer than is read, and `bad_path`
 *   where `path` is not a file's path
 */
export function raw(repository: Repository, path: string, reference?: string): ReadRaw {
    const checked = checkedPath(path);
    const named = reference === undefined ? undefined : queried(reference);
    const asked = named === undefined ? '' : `?ref=${named}`;
    let request: HttpRequest;
    switch (repository.forge()) {
        case 'github':
            request = accepting(
                get(repository, `/contents/${pathSegments(checked)}${asked}`),
                GITHUB_RAW,
            );
            break;
        case 'gitlab':
            request = get(
                repository,
                `/repository/files/${escaped(checked)}/raw?ref=${named ?? HEAD}`,
            );
            break;
        default:
            request = get(repository, `/raw/${pathSegments(checked)}${asked}`);
    }
    return new ReadRaw(repository.forge(), request);
}
