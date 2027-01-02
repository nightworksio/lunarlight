// A tree whose absence is confirmed: a listing that finds nothing only where nothing is there, for a
// caller that acts on a tree it is told is empty.
//
// GitHub and GitLab answer a tree that is not there by a status that says so. Forgejo answers `400`
// of every tree it did not read, one that is not there and one it could not read alike, so its
// answer alone does not say which it was.

import {
    Entry,
    type Flow,
    type ForgeError,
    type HttpRequest,
    type HttpResponse,
    type Listed,
    type Listing,
    type Repository,
    type Send,
    type Step,
} from '@nightworksio/lunarlight-forge';
import { checked, refused } from '@nightworksio/lunarlight-forge/family/answer';
import { run } from '@nightworksio/lunarlight-http';

/** A directory listed for whether it holds one below it. */
interface Above {
    readonly listing: Listing<Entry>;
    /** Its path, or nothing where it is the root. */
    readonly path: string | undefined;
    /** The path of the directory below it that was not read. */
    readonly below: string;
}

/** What stands open once Forgejo answered that it did not read the tree. */
interface Doubt {
    /** Its refusal of the tree asked for, which is thrown where the tree is there. */
    readonly refusal: ForgeError;
    /** The directory being listed, or nothing where the commit is asked for. */
    readonly above: Above | undefined;
}

/** What a flow that is done with a tree that is not there answers. */
const ABSENT: Step<Listed<Entry> | undefined> = { act: 'done', found: undefined };

/**
 * Whether `listed`, what is in a directory, leaves open that a directory is at `below` in it: it
 * names one there, or it was not listed whole and names nothing there.
 */
function mayHold(listed: Listed<Entry>, below: string): boolean {
    const entry = listed.items().find((one) => one.path() === below);
    return entry === undefined ? !listed.whole() : entry.kind() === 'directory';
}

/**
 * The flow that lists a tree and confirms that one it finds nothing of is not there, as
 * {@link confirmedTree} and {@link confirmedDirectory} make it.
 *
 * Where Forgejo answers `400`, the directory above the one asked for is listed, and the one above
 * that where it is not read either, up to the root. The first that is read says whether the
 * directory below it is there. Where the root is not read, the commit of the reference is asked for,
 * which Forgejo answers `404` where there is none.
 *
 * GitHub and GitLab are asked for the tree alone, as `Repository.tree` asks them.
 */
export class Confirming implements Flow<Listed<Entry> | undefined> {
    readonly #repository: Repository;
    readonly #reference: string;
    readonly #path: string | undefined;
    readonly #listing: Listing<Entry>;
    #doubt: Doubt | undefined;

    /** @internal */
    constructor(
        repository: Repository,
        reference: string,
        path: string | undefined,
        deep: boolean,
    ) {
        this.#repository = repository;
        this.#reference = reference;
        this.#path = path;
        this.#listing = Entry.listing(repository, reference, path, deep);
    }

    start(): HttpRequest {
        this.#doubt = undefined;
        return this.#listing.start();
    }

    /**
     * @throws {ForgeError} as a `Listing`'s answer does; and Forgejo's own refusal of the tree where
     *   a directory above it that is read names it, or is longer than is read and does not, or where
     *   none is read and the commit is there
     */
    answer(response: HttpResponse): Step<Listed<Entry> | undefined> {
        const forge = this.#repository.forge();
        // On another forge a listing throws at a `400`, so none is read past here.
        const unread = response.status === 400;
        const doubt = this.#doubt;
        if (doubt === undefined) {
            const step = this.#listing.answer(response);
            return unread ? this.#askAbove(refused(forge, response), this.#path) : step;
        }
        const { refusal, above } = doubt;
        if (above === undefined) {
            if (response.status === 404) {
                return ABSENT;
            }
            checked(forge, response);
            throw refusal;
        }
        const step = above.listing.answer(response);
        if (step.act === 'send') {
            return step;
        }
        if (unread) {
            return this.#askAbove(refusal, above.path);
        }
        if (step.found !== undefined && mayHold(step.found, above.below)) {
            throw refusal;
        }
        return ABSENT;
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Listed<Entry> | undefined> {
        return run(this, send);
    }

    /**
     * Asks what is above `unread`, the path of a directory that was not read, or nothing for the
     * root: the listing of the directory it is in, or the commit where it is the root. `refusal` is
     * the refusal of the tree the caller asked for.
     */
    #askAbove(refusal: ForgeError, unread: string | undefined): Step<Listed<Entry> | undefined> {
        if (unread === undefined) {
            this.#doubt = { refusal, above: undefined };
            const request = this.#repository.commit(this.#reference).start();
            return { act: 'send', request };
        }
        const above = unread.split('/').slice(0, -1).join('/');
        const path = above === '' ? undefined : above;
        const listing = Entry.listing(this.#repository, this.#reference, path, false);
        this.#doubt = { refusal, above: { listing, path, below: unread } };
        return { act: 'send', request: listing.start() };
    }
}

/**
 * The flow that lists what `Repository.tree` lists, and finds nothing only where nothing is there:
 * for a caller that acts on a tree it is told is empty, as one that keeps its state in it does.
 *
 * Forgejo answers a tree it could not read as it answers one that is not there. So where it says so,
 * the directories above are asked, and a tree one of them names is refused in place of found empty.
 *
 * @throws {ForgeError} as `Repository.tree` does
 */
export function confirmedTree(
    repository: Repository,
    reference: string,
    path?: string,
): Confirming {
    return new Confirming(repository, reference, path, true);
}

/**
 * The flow that lists what `directory` lists, and finds nothing only where nothing is there, as
 * {@link confirmedTree} says.
 *
 * @throws {ForgeError} as `Repository.tree` does
 */
export function confirmedDirectory(
    repository: Repository,
    reference: string,
    path?: string,
): Confirming {
    return new Confirming(repository, reference, path, false);
}
