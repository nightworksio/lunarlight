// An item listed across an owner's repositories, with the repository it is in beside it: the pull
// requests open across an owner.

import {
    type Forge,
    ForgeError,
    Listing,
    type Owner,
    PullRequest,
} from '@nightworksio/lunarlight-forge';
import { lower } from '@nightworksio/lunarlight-shared';
import { queried } from '@nightworksio/lunarlight-forge/family/ask';
import { pageSize } from '@nightworksio/lunarlight-forge/family/listing';
import {
    type Members,
    beforeLast,
    flag,
    items,
    listed,
    maybe,
    maybeNumber,
    maybeText,
    members,
    root,
} from '@nightworksio/lunarlight-forge/family/read';

import { Detailed } from './detail.ts';
import type { Node } from './node.ts';

/**
 * An item listed across an owner's repositories, with the repository it is in, as the listing
 * names it.
 */
export class Located<T> {
    readonly #repository: string | undefined;
    readonly #repositoryId: number | undefined;
    readonly #item: T;

    /** @internal */
    constructor(repository: string | undefined, repositoryId: number | undefined, item: T) {
        this.#repository = repository;
        this.#repositoryId = repositoryId;
        this.#item = item;
    }

    /** The full path of the repository it is in, such as `acme/app`, where the listing names it. */
    repository(): string | undefined {
        return this.#repository;
    }

    /**
     * The forge's number of the repository it is in, where the listing names it: GitLab's and
     * Forgejo's, not GitHub's search's.
     */
    repositoryId(): number | undefined {
        return this.#repositoryId;
    }

    /** The item. */
    item(): T {
        return this.#item;
    }
}

/** What GitHub's API names a repository below. */
const REPOS = '/repos/';

/**
 * The full path of the repository GitHub's API names `url`: what follows its last `/repos/`, as
 * `https://api.github.com/repos/acme/app` names `acme/app`, where that is an owner and a name.
 */
function pathOf(url: string): string | undefined {
    const at = url.lastIndexOf(REPOS);
    if (at < 0) {
        return undefined;
    }
    const path = url.slice(at + REPOS.length);
    const parts = path.split('/');
    return parts.length === 2 && parts.every((part) => part !== '') ? path : undefined;
}

/** `found`, a draft where `draft` says so beside what it says itself. */
function drafted(found: Detailed, draft: boolean): Detailed {
    if (!draft || found.pull().draft()) {
        return found;
    }
    const pull = found.pull();
    return found.with(
        PullRequest.of({
            number: pull.number(),
            title: pull.title(),
            body: pull.body(),
            state: pull.state(),
            draft: true,
            author: pull.author(),
            base: pull.base(),
            head: pull.head(),
            headSha: pull.headSha(),
            mergedBy: pull.mergedBy(),
            labels: pull.labels(),
            url: pull.url(),
            created: pull.created(),
            updated: pull.updated(),
            merged: pull.merged(),
            closed: pull.closed(),
        }),
    );
}

/**
 * The pull request `node`, an issue GitHub's search or Forgejo's issue search lists, is, with the
 * repository it is in: nothing where it is no pull request. Each item is read in a pull request's
 * shape, as the Rust crate reads it, so an item of another shape refuses the page alike; what an
 * item says, its state and its times, is read of a pull request alone, so an issue that is none is
 * passed over whatever it says. Forgejo's search tells a draft in its `pull_request` alone.
 */
function found(forge: Forge, node: Node): Located<Detailed> | undefined {
    const issue = members(node);
    const holder = maybe(issue, 'repository');
    const held: Members | undefined = holder === undefined ? undefined : members(holder);
    const url = maybeText(issue, 'repository_url');
    const named = held === undefined ? undefined : maybeText(held, 'full_name');
    const id = held === undefined ? undefined : maybeNumber(held, 'id');
    const meta = maybe(issue, 'pull_request');
    if (meta === undefined) {
        Detailed.shaped(forge, node);
        return undefined;
    }
    const item = drafted(Detailed.read(forge, node), flag(members(meta), 'draft'));
    return new Located(named ?? (url === undefined ? undefined : pathOf(url)), id, item);
}

/** The pull requests among the items `nodes`. */
function foundAmong(forge: Forge, nodes: readonly Node[]): Located<Detailed>[] {
    return nodes.flatMap((node) => found(forge, node) ?? []);
}

/**
 * The open pull requests one page of GitHub's search lists for the owner `login`, and how many items
 * it lists in all.
 *
 * A search is a text GitHub reads, so what it lists is held to the owner too: a pull request said
 * to be in another's repository is left out.
 */
function searched(
    forge: Forge,
    login: string,
    body: string,
): readonly [readonly Located<Detailed>[], number] {
    const nodes = listed(members(root(body)), 'items');
    const owned = `${lower(login)}/`;
    const pulls = foundAmong(forge, nodes).filter((one) => {
        const path = one.repository();
        return path === undefined || lower(path).startsWith(owned);
    });
    return [pulls, nodes.length];
}

/** The merge request `node`, as GitLab lists a group's, with the project its reference names. */
function lab(node: Node): Located<Detailed> {
    const references = maybe(members(node), 'references');
    const full = references === undefined ? undefined : maybeText(members(references), 'full');
    const item = Detailed.read('gitlab', node);
    const path = full === undefined ? undefined : beforeLast(full, '!');
    return new Located(path, item.repositoryId(), item);
}

/**
 * The open pull requests one page of GitLab's merge requests of a group or Forgejo's issue search
 * lists, and how many items it lists in all.
 */
function page(forge: Forge, body: string): readonly [readonly Located<Detailed>[], number] {
    const nodes = items(root(body));
    const pulls = forge === 'gitlab' ? nodes.map(lab) : foundAmong(forge, nodes);
    return [pulls, nodes.length];
}

/**
 * The flow that lists the pull requests open across `owner`'s repositories, each with the
 * repository it is in: GitHub's search of them, the most recently changed first, whose `total`
 * says how many it found, of which it lists no more than the first thousand, and of which one it
 * says is in another owner's repository is left out; GitLab's merge requests of a group and every
 * project below it, the most recently changed first, counted as GitLab counts any listing; and
 * Forgejo's issue search of the owner's pull requests, in the order Forgejo lists them.
 *
 * A pull request listed so says what its listing says of it: GitHub's search and Forgejo's names
 * neither its base nor its head, which `pullDetailed` reads.
 *
 * @throws {ForgeError} `unsupported` where it is a GitLab user, whose merge requests GitLab lists
 *   only by who wrote or reviews them; and `bad_name` where its login is too long to be asked in a
 *   query
 */
export function openPulls(owner: Owner): Listing<Located<Detailed>> {
    const api = owner.api();
    const size = String(pageSize(api));
    switch (owner.forge()) {
        case 'github': {
            const qualifier = owner.kind() === 'organization' ? 'org' : 'user';
            const query = queried(`is:pr is:open ${qualifier}:${owner.login()}`);
            const first = `${api.base()}/search/issues?q=${query}&sort=updated&order=desc&per_page=${size}`;
            return new Listing(api, first, (forge: Forge, body: string) =>
                searched(forge, owner.login(), body),
            );
        }
        case 'gitlab': {
            if (owner.kind() !== 'organization') {
                throw new ForgeError('unsupported');
            }
            const tail = `/merge_requests?state=opened&scope=all&order_by=updated_at&sort=desc&per_page=${size}`;
            return new Listing(api, owner.url() + tail, page);
        }
        default: {
            const login = queried(owner.login());
            const first = `${api.base()}/repos/issues/search?type=pulls&state=open&owner=${login}&limit=${size}`;
            return new Listing(api, first, page);
        }
    }
}
