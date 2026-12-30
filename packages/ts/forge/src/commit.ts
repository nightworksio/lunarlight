// A commit, as each forge describes it, read from the JSON the forge writes it in, and who git
// recorded made and committed it.

import { Stamped } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import { Account, Person, type Weighed, weighed } from './account.ts';
import type { Forge } from './forge.ts';
import {
    atAny,
    items,
    listed,
    maybe,
    maybeText,
    members,
    needFlag,
    needed,
    root,
    text,
    texts,
} from './read.ts';

/** What a commit holds. */
interface CommitFields {
    readonly sha: string;
    readonly message: string;
    readonly author: Person | undefined;
    readonly committer: Person | undefined;
    readonly login: string | undefined;
    readonly parents: readonly string[];
    readonly url: string | undefined;
    /** Whether its signature was verified, where the forge says; a push's commits never say. */
    readonly verified?: boolean | undefined;
}

/** A commit, as any of the forges describes it. */
export class Commit {
    readonly #of: CommitFields;

    private constructor(fields: CommitFields) {
        this.#of = fields;
    }

    /**
     * The commit `node` describes, as `forge` writes one.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Commit {
        if (forge === 'gitlab') {
            const found = members(node);
            const read = {
                sha: text(found, 'id'),
                message: text(found, 'message'),
                authorName: maybeText(found, 'author_name'),
                authorEmail: maybeText(found, 'author_email'),
                authored: maybeText(found, 'authored_date'),
                committerName: maybeText(found, 'committer_name'),
                committerEmail: maybeText(found, 'committer_email'),
                committed: maybeText(found, 'committed_date'),
                parents: texts(found, 'parent_ids'),
                url: maybeText(found, 'web_url'),
            };
            return new Commit({
                sha: read.sha,
                message: read.message,
                author: person(read.authorName, read.authorEmail, read.authored),
                committer: person(read.committerName, read.committerEmail, read.committed),
                login: undefined,
                parents: read.parents,
                url: read.url,
                verified: undefined,
            });
        }
        const found = members(node);
        const sha = text(found, 'sha');
        const url = maybeText(found, 'html_url');
        const git = members(needed(found, 'commit'));
        const message = text(git, 'message');
        const author = hubPerson(maybe(git, 'author'));
        const committer = hubPerson(maybe(git, 'committer'));
        const verification = maybe(git, 'verification');
        const verified =
            verification === undefined ? undefined : needFlag(members(verification), 'verified');
        // The account GitHub matched is read whole, as an account is, though its login alone is kept.
        const login = Account.maybe(forge, maybe(found, 'author'))?.login();
        const parents = listed(found, 'parents').map((parent) => text(members(parent), 'sha'));
        return new Commit({ sha, message, author, committer, login, parents, url, verified });
    }

    /** Made by forge and the packages of its families, of what a forge answered. */
    static of(fields: CommitFields): Commit {
        return new Commit(fields);
    }

    /**
     * Each commit one page of `forge`'s lists, as a poll weighs it: by its sha alone, since its
     * dates are its author's and its committer's to write, and a rebase or a clock set wrong
     * leaves them in any order.
     *
     * @internal
     */
    static weighed(forge: Forge, body: string): readonly Weighed<Commit>[] {
        return weighed(forge, body, (on, node) => {
            const commit = Commit.read(on, node);
            return [new Stamped(commit.sha(), undefined), commit];
        });
    }

    /**
     * The commit `forge` answered with.
     *
     * @internal
     */
    static one(forge: Forge, body: string): Commit {
        return Commit.read(forge, root(body));
    }

    /**
     * The first commit `forge` listed, the newest, or nothing where it listed none: every commit
     * of the page is read, so a page that is not commits is refused whichever of them is asked for.
     *
     * @internal
     */
    static newest(forge: Forge, body: string): Commit | undefined {
        return items(root(body)).map((node) => Commit.read(forge, node))[0];
    }

    /** Its object id. */
    sha(): string {
        return this.#of.sha;
    }

    /** Its message, whole. */
    message(): string {
        return this.#of.message;
    }

    /** Who wrote it. */
    author(): Person | undefined {
        return this.#of.author;
    }

    /** Who committed it. */
    committer(): Person | undefined {
        return this.#of.committer;
    }

    /**
     * The login of the account GitHub or Forgejo matched its author's email to, where they matched
     * one. GitLab matches none in its answer.
     */
    login(): string | undefined {
        return this.#of.login;
    }

    /** The object ids of its parents, in order. */
    parents(): readonly string[] {
        return this.#of.parents;
    }

    /** Its web page, where the forge names one. */
    url(): string | undefined {
        return this.#of.url;
    }

    /**
     * Whether the forge verified its signature, as GitHub and Forgejo say where they read it:
     * `false` where it is unsigned, or signed by a key the forge does not tie to its author, as a
     * commit GitHub made through its own API is signed by GitHub's. GitLab says nothing of it in a
     * commit, nor Forgejo in a listing of commits, which is asked not to work it out for each, nor
     * any forge in a push's commits.
     */
    verified(): boolean | undefined {
        return this.#of.verified;
    }
}

/** Someone git recorded, as GitHub and Forgejo write them. */
function hubPerson(node: Node | undefined): Person | undefined {
    if (node === undefined) {
        return undefined;
    }
    const found = members(node);
    return new Person(text(found, 'name'), text(found, 'email'), atAny(maybeText(found, 'date')));
}

/** Someone git recorded, from GitLab's three fields, where it names them. */
function person(
    name: string | undefined,
    email: string | undefined,
    date: string | undefined,
): Person | undefined {
    const when = atAny(date);
    return name === undefined && email === undefined
        ? undefined
        : new Person(name ?? '', email ?? '', when);
}
