// Who a commit says wrote it, and who committed it.
//
// A forge names the token's account as both where a write names neither. GitHub's REST API and
// Forgejo's take an author and a committer, each a name and an email
// (<https://docs.github.com/en/rest/repos/contents>, <https://docs.github.com/en/rest/git/commits>,
// and Forgejo's `Identity` of <https://codeberg.org/api/swagger>). GitLab's commits API takes an
// author alone, by `author_name` and `author_email`, and commits as the token's account
// (<https://docs.gitlab.com/api/commits/#create-a-commit-with-multiple-files-and-actions>).
// GitHub's GraphQL API takes neither: `createCommitOnBranch` commits as the token's account.

import { longerThan } from '@nightworksio/lunarlight-shared';

import type { Members } from './body.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';
import { MOST_NAME, blank } from './names.ts';

/** A person a commit names, as its author or its committer: a name and an email, as git writes one. */
export class Author {
    readonly #name: string;
    readonly #email: string;

    private constructor(name: string, email: string) {
        this.#name = name;
        this.#email = email;
    }

    /** The person named `name`, at `email`. */
    static new(name: string, email: string): Author {
        return new Author(name, email);
    }

    /** The name. */
    name(): string {
        return this.#name;
    }

    /** The email. */
    email(): string {
        return this.#email;
    }

    /** The person as a forge's REST API takes one. */
    toJSON(): { name: string; email: string } {
        return { name: this.#name, email: this.#email };
    }
}

/** Who a commit names, where its caller names anyone. */
export interface Signed {
    readonly author?: Author | undefined;
    readonly committer?: Author | undefined;
}

/** What git tells a name from its email by, a line of a commit from the next, and a NUL. */
const UNWRITTEN = /[<>\n\r\0]/u;

/**
 * Nothing, where git writes `person` as it is.
 *
 * @throws {ForgeError} `empty` where its name or its email is blank, and `bad_name` where either is
 *   longer than {@link MOST_NAME} or holds a `<`, a `>` or a line end, by which git tells a name
 *   from its email and a line of a commit from the next, or a NUL
 */
function checkedPerson(person: Author): void {
    for (const part of [person.name(), person.email()]) {
        if (blank(part)) {
            throw new ForgeError('empty');
        }
        if (longerThan(part, MOST_NAME) || UNWRITTEN.test(part)) {
            throw new ForgeError('bad_name');
        }
    }
}

/**
 * Nothing, where a commit on `forge` names whom `signed` names.
 *
 * @throws {ForgeError} as an {@link Author} is refused, and `unsupported` where it names a
 *   committer on GitLab, which commits as the token's account
 *
 * @internal
 */
export function checkedSigned(signed: Signed, forge: Forge): void {
    for (const person of [signed.author, signed.committer]) {
        if (person !== undefined) {
            checkedPerson(person);
        }
    }
    if (forge === 'gitlab' && signed.committer !== undefined) {
        throw new ForgeError('unsupported');
    }
}

/**
 * Nothing, where a commit of GitHub's GraphQL API names whom `signed` names: no one.
 *
 * @throws {ForgeError} `unsupported` where it names anyone
 *
 * @internal
 */
export function unnamed(signed: Signed): void {
    if (signed.author !== undefined || signed.committer !== undefined) {
        throw new ForgeError('unsupported');
    }
}

/**
 * `body`, the JSON object of a request that makes a commit on `forge`, naming whom `signed` names,
 * as that forge takes them.
 *
 * @internal
 */
export function signedOnto(signed: Signed, forge: Forge, body: Members): Members {
    const { author, committer } = signed;
    if (forge === 'gitlab') {
        return author === undefined
            ? body
            : { ...body, author_name: author.name(), author_email: author.email() };
    }
    return {
        ...body,
        ...(author === undefined ? {} : { author: author.toJSON() }),
        ...(committer === undefined ? {} : { committer: committer.toJSON() }),
    };
}
